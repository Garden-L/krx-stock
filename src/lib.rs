//! KRX(`data.krx.co.kr`) 하루치 전종목 시세·투자자별 매매·업종별 수급을 모은다.
//! 비공식 웹 화면을 그대로 따라가는 수집기이므로, KRX가 화면을 바꾸면 깨질 수 있다.

pub mod auth;
pub mod collect;
pub mod csv_out;
pub mod krx;
pub mod model;
pub mod number;

use thiserror::Error;

use crate::collect::{AssembleError, SectorRow, StockRow, aggregate_sectors, assemble_market};
use crate::model::{Investor, Market};

#[derive(Debug, Error)]
pub enum CollectError {
    #[error(transparent)]
    Login(#[from] auth::LoginError),
    #[error(transparent)]
    Fetch(#[from] krx::FetchError),
    #[error(transparent)]
    Assemble(#[from] AssembleError),
    #[error("{market} {date}: 업종 분류 응답이 비어 있습니다 (로그인 실패나 KRX 응답 변경을 의심해야 합니다)")]
    EmptySectorResponse { market: &'static str, date: String },
}

/// 쿠키 저장소를 켠 HTTP 클라이언트를 만든다. 로그인과 이후 조회에 같은
/// 클라이언트를 재사용해야 세션 쿠키가 유지된다.
pub fn build_client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .cookie_store(true)
        .timeout(std::time::Duration::from_secs(30))
        .build()
}

/// 로그인한 `client`로 하루치 데이터를 모두 받아 종목별·업종별 행을 만든다.
pub async fn collect_date(client: &reqwest::Client, date: &str) -> Result<(Vec<StockRow>, Vec<SectorRow>), CollectError> {
    let mut all_stocks = Vec::new();
    for market in Market::ALL {
        let prices = krx::daily_quotes(client, date, market).await?;
        let sectors = krx::sector_classification(client, date, market).await?;
        if sectors.is_empty() {
            return Err(CollectError::EmptySectorResponse { market: market.label(), date: date.to_owned() });
        }

        let mut flows_by_investor = Vec::with_capacity(Investor::ALL.len());
        for investor in Investor::ALL {
            let flows = krx::investor_net_purchases(client, date, market, investor).await?;
            flows_by_investor.push((investor, flows));
        }

        let rows = assemble_market(market, date, &prices, &sectors, &flows_by_investor)?;
        all_stocks.extend(rows);
    }
    let sectors = aggregate_sectors(&all_stocks);
    Ok((all_stocks, sectors))
}
