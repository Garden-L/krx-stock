use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use chrono::NaiveDate;

fn is_trading_date(value: &str) -> bool {
    value.len() == 8 && value.bytes().all(|b| b.is_ascii_digit())
}

fn parse_date(value: &str) -> Result<NaiveDate> {
    if !is_trading_date(value) {
        bail!("날짜는 YYYYMMDD 형식이어야 합니다 (받은 값: {value})");
    }
    NaiveDate::parse_from_str(value, "%Y%m%d").with_context(|| format!("존재하지 않는 날짜입니다: {value}"))
}

fn read_credentials() -> Result<(String, String)> {
    let id = std::env::var("KRX_ID").context("KRX_ID 환경 변수가 필요합니다 (data.krx.co.kr 회원 계정)")?;
    let password = std::env::var("KRX_PW").context("KRX_PW 환경 변수가 필요합니다 (data.krx.co.kr 회원 계정)")?;
    Ok((id, password))
}

enum Command {
    CollectOne { date: String, out: PathBuf },
    Backfill { options: krx_stock::backfill::BackfillOptions, out: PathBuf },
}

fn usage() -> &'static str {
    "사용법:\n  krx-stock <YYYYMMDD> [--out <디렉터리>]\n  krx-stock backfill --days <N> [--until <YYYYMMDD>] [--out <디렉터리>] [--request-delay-ms <MS>] [--day-delay-ms <MS>]"
}

fn parse_args() -> Result<Command> {
    let mut args = std::env::args().skip(1);
    let first = args.next().context(usage())?;

    if first == "backfill" {
        let mut days: Option<u32> = None;
        let mut until = chrono::Local::now().date_naive() - chrono::Duration::days(1);
        let mut out = PathBuf::from("data");
        let mut request_delay_ms = krx_stock::DEFAULT_REQUEST_DELAY_MS;
        let mut day_delay_ms = 3_000u64;

        while let Some(flag) = args.next() {
            match flag.as_str() {
                "--days" => days = Some(args.next().context("--days 뒤에 숫자가 필요합니다")?.parse().context("--days는 정수여야 합니다")?),
                "--until" => until = parse_date(&args.next().context("--until 뒤에 YYYYMMDD가 필요합니다")?)?,
                "--out" => out = PathBuf::from(args.next().context("--out 뒤에 디렉터리 경로가 필요합니다")?),
                "--request-delay-ms" => {
                    request_delay_ms = args.next().context("--request-delay-ms 뒤에 숫자가 필요합니다")?.parse().context("밀리초는 정수여야 합니다")?
                }
                "--day-delay-ms" => {
                    day_delay_ms = args.next().context("--day-delay-ms 뒤에 숫자가 필요합니다")?.parse().context("밀리초는 정수여야 합니다")?
                }
                other => bail!("알 수 없는 옵션: {other}\n\n{}", usage()),
            }
        }
        let target_days = days.context(format!("--days는 필수입니다\n\n{}", usage()))?;
        return Ok(Command::Backfill {
            options: krx_stock::backfill::BackfillOptions {
                until,
                target_days,
                request_delay: Duration::from_millis(request_delay_ms),
                day_delay: Duration::from_millis(day_delay_ms),
            },
            out,
        });
    }

    if !is_trading_date(&first) {
        bail!("날짜는 YYYYMMDD 형식이어야 합니다 (받은 값: {first})\n\n{}", usage());
    }
    let mut out = PathBuf::from("data");
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--out" => out = PathBuf::from(args.next().context("--out 뒤에 디렉터리 경로가 필요합니다")?),
            other => bail!("알 수 없는 옵션: {other}"),
        }
    }
    Ok(Command::CollectOne { date: first, out })
}

async fn run_one(date: &str, out: &PathBuf) -> Result<()> {
    let (id, password) = read_credentials()?;
    let client = krx_stock::build_client().context("HTTP 클라이언트를 만들지 못했습니다")?;
    krx_stock::auth::login(&client, &id, &password).await.context("KRX 로그인에 실패했습니다")?;

    let delay = Duration::from_millis(krx_stock::DEFAULT_REQUEST_DELAY_MS);
    let (stocks, sectors) = krx_stock::collect_date(&client, date, delay)
        .await
        .with_context(|| format!("{date} 데이터를 모으지 못했습니다"))?;

    std::fs::create_dir_all(out).with_context(|| format!("{} 디렉터리를 만들지 못했습니다", out.display()))?;
    let stocks_path = out.join(format!("{date}-stocks.csv"));
    let sectors_path = out.join(format!("{date}-sectors.csv"));
    krx_stock::csv_out::write_stocks_csv(&stocks_path, &stocks)?;
    krx_stock::csv_out::write_sectors_csv(&sectors_path, &sectors)?;

    println!(
        "저장: {} ({}행), {} ({}행)",
        stocks_path.display(),
        stocks.len(),
        sectors_path.display(),
        sectors.len()
    );
    Ok(())
}

async fn run_backfill(options: krx_stock::backfill::BackfillOptions, out: &PathBuf) -> Result<()> {
    let (id, password) = read_credentials()?;
    std::fs::create_dir_all(out).with_context(|| format!("{} 디렉터리를 만들지 못했습니다", out.display()))?;

    println!(
        "{}일치를 {}부터 거슬러 모읍니다 (요청 간 {}ms, 날짜 간 추가로 {}ms).",
        options.target_days,
        options.until.format("%Y-%m-%d"),
        options.request_delay.as_millis(),
        options.day_delay.as_millis()
    );

    let summary = krx_stock::backfill::run(&id, &password, &options, out, |outcome| {
        use krx_stock::backfill::DayOutcome;
        match outcome {
            DayOutcome::AlreadyCollected { date } => println!("{}: 이미 있음, 건너뜀", date.format("%Y-%m-%d")),
            DayOutcome::Weekend { date } => println!("{}: 주말, 건너뜀", date.format("%Y-%m-%d")),
            DayOutcome::Holiday { date } => println!("{}: 휴장일로 보여 건너뜀", date.format("%Y-%m-%d")),
            DayOutcome::Collected { date, stocks, sectors } => {
                println!("{}: 수집 완료 (종목 {stocks}행, 업종 {sectors}행)", date.format("%Y-%m-%d"))
            }
        }
    })
    .await
    .context("배치 수집이 중간에 멈췄습니다")?;

    println!(
        "완료: 새로 수집 {}일, 이미 있던 날 {}일, 휴장일 {}일, 주말 {}일",
        summary.collected, summary.already_had, summary.holidays, summary.weekends
    );
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    match parse_args()? {
        Command::CollectOne { date, out } => run_one(&date, &out).await,
        Command::Backfill { options, out } => run_backfill(options, &out).await,
    }
}
