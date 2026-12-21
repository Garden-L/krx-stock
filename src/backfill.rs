//! 여러 거래일을 천천히, 중단에서 다시 이어갈 수 있게 모은다.
//!
//! KRX 로그인 세션은 1시간 정도면 만료된다고 봐야 한다(`auth` 모듈 참고).
//! 100일을 모으는 데 한 시간을 넘길 수 있으므로, 일정 시간이 지나면
//! 재로그인한다. 이미 받아둔 날짜는 네트워크를 타지 않고 건너뛴다.

use std::path::Path;
use std::time::{Duration, Instant};

use chrono::{Datelike, Duration as ChronoDuration, NaiveDate, Weekday};
use thiserror::Error;

use crate::collect::AssembleError;
use crate::{CollectError, auth, collect_date, csv_out};

/// 재로그인 전까지 세션을 믿고 쓰는 최대 시간. KRX 세션 만료(약 1시간)보다
/// 넉넉히 짧게 잡아, 만료되기 전에 항상 먼저 갱신한다.
pub const RELOGIN_INTERVAL: Duration = Duration::from_secs(40 * 60);

#[derive(Debug, Error)]
pub enum BackfillError {
    #[error("HTTP 클라이언트를 만들지 못했습니다: {0}")]
    Client(#[from] reqwest::Error),
    #[error(transparent)]
    Login(#[from] auth::LoginError),
    #[error(transparent)]
    Collect(#[from] CollectError),
    #[error("{0}: CSV를 쓰지 못했습니다")]
    Write(#[from] anyhow::Error),
}

#[derive(Debug, Clone)]
pub struct BackfillOptions {
    /// 이 날짜부터 거슬러 올라간다.
    pub until: NaiveDate,
    /// 모으려는 거래일 수(이미 파일이 있는 날짜도 센다).
    pub target_days: u32,
    /// 한 번의 KRX 요청 뒤에 쉬는 시간.
    pub request_delay: Duration,
    /// 하루치를 다 받은 뒤, 다음 날짜로 넘어가기 전에 더 쉬는 시간.
    pub day_delay: Duration,
}

#[derive(Debug, Clone)]
pub enum DayOutcome {
    /// 이미 두 CSV가 모두 있어 건너뛰었다(네트워크 호출 없음).
    AlreadyCollected { date: NaiveDate },
    /// 주말이라 건너뛰었다(네트워크 호출 없음).
    Weekend { date: NaiveDate },
    /// 휴장일로 보여 건너뛰었다(가격 조회 1번만 보냄).
    Holiday { date: NaiveDate },
    /// 실제로 받아 CSV 두 개를 썼다.
    Collected { date: NaiveDate, stocks: usize, sectors: usize },
}

#[derive(Debug, Default)]
pub struct BackfillSummary {
    pub collected: u32,
    pub already_had: u32,
    pub holidays: u32,
    pub weekends: u32,
}

fn format_date(date: NaiveDate) -> String {
    date.format("%Y%m%d").to_string()
}

fn already_collected(out_dir: &Path, date: NaiveDate) -> bool {
    let formatted = format_date(date);
    out_dir.join(format!("{formatted}-stocks.csv")).exists() && out_dir.join(format!("{formatted}-sectors.csv")).exists()
}

/// `id`/`password`로 로그인한 뒤, `options.until`부터 거슬러 올라가며
/// `options.target_days`만큼 모은다. 날마다 `on_day`로 진행 상황을 알린다.
///
/// 휴장일은 건너뛰고 계속하지만, 그 밖의 오류(로그인 거부, 업종·투자자
/// 응답이 비정상적으로 비어 있음, 숫자 파싱 실패 등)는 바로 멈춘다 —
/// 세션이 잘못됐을 때 나머지 날짜를 향해 계속 두드리지 않기 위해서다.
///
/// 재로그인할 때마다 쿠키를 비운 새 클라이언트로 다시 로그인한다. 기존
/// 세션 쿠키를 들고 로그인 엔드포인트를 다시 치면 KRX가 "이미 로그인된
/// 세션"으로 보고 평소와 다른 응답(빈 `_error_code`)을 주는 걸 실제로
/// 겪었다(pykrx의 `KRXSession.refresh()`도 재로그인 전에 세션을 새로 만든다).
pub async fn run(
    id: &str,
    password: &str,
    options: &BackfillOptions,
    out_dir: &Path,
    mut on_day: impl FnMut(&DayOutcome),
) -> Result<BackfillSummary, BackfillError> {
    let mut client = crate::build_client()?;
    auth::login(&client, id, password).await?;
    let mut last_login = Instant::now();

    let mut summary = BackfillSummary::default();
    let mut date = options.until;
    // 주말·휴장일 건너뛰기를 포함해도 끝없이 과거로 가지 않도록 안전판을 둔다.
    let max_attempts = options.target_days.saturating_mul(3).saturating_add(30);
    let mut attempts = 0u32;

    while summary.collected + summary.already_had < options.target_days && attempts < max_attempts {
        attempts += 1;

        if matches!(date.weekday(), Weekday::Sat | Weekday::Sun) {
            on_day(&DayOutcome::Weekend { date });
            summary.weekends += 1;
            date -= ChronoDuration::days(1);
            continue;
        }

        if already_collected(out_dir, date) {
            on_day(&DayOutcome::AlreadyCollected { date });
            summary.already_had += 1;
            date -= ChronoDuration::days(1);
            continue;
        }

        if last_login.elapsed() > RELOGIN_INTERVAL {
            client = crate::build_client()?;
            auth::login(&client, id, password).await?;
            last_login = Instant::now();
        }

        let formatted = format_date(date);
        match collect_date(&client, &formatted, options.request_delay).await {
            Ok((stocks, sectors)) => {
                csv_out::write_stocks_csv(&out_dir.join(format!("{formatted}-stocks.csv")), &stocks)?;
                csv_out::write_sectors_csv(&out_dir.join(format!("{formatted}-sectors.csv")), &sectors)?;
                on_day(&DayOutcome::Collected { date, stocks: stocks.len(), sectors: sectors.len() });
                summary.collected += 1;
            }
            Err(CollectError::Assemble(AssembleError::Holiday { .. })) => {
                on_day(&DayOutcome::Holiday { date });
                summary.holidays += 1;
            }
            Err(other) => return Err(other.into()),
        }

        tokio::time::sleep(options.day_delay).await;
        date -= ChronoDuration::days(1);
    }

    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn already_collected_requires_both_files() {
        let dir = tempfile_dir();
        let date = NaiveDate::from_ymd_opt(2026, 12, 18).unwrap();
        assert!(!already_collected(&dir, date));

        std::fs::write(dir.join("20261218-stocks.csv"), "x").unwrap();
        assert!(!already_collected(&dir, date), "sectors.csv 없이는 완료로 보면 안 된다");

        std::fs::write(dir.join("20261218-sectors.csv"), "x").unwrap();
        assert!(already_collected(&dir, date));

        std::fs::remove_dir_all(&dir).ok();
    }

    fn tempfile_dir() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("krx-stock-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}
