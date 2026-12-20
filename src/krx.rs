//! `getJsonData.cmd`로 보내는 세 가지 조회. `bld` 값은 KRX 화면이 쓰는
//! 내부 통계표 ID이며, 공식 문서는 없다(비공식 데이터 수집).

use thiserror::Error;

use crate::auth::USER_AGENT;
use crate::model::{FlowResponse, Investor, Market, PriceResponse, RawFlowRow, RawPriceRow, RawSectorRow, SectorResponse};

const DATA_URL: &str = "https://data.krx.co.kr/comm/bldAttendant/getJsonData.cmd";
const REFERER: &str = "https://data.krx.co.kr/contents/MDC/MDI/outerLoader/index.cmd";

#[derive(Debug, Error)]
pub enum FetchError {
    #[error("KRX 요청 실패: {0}")]
    Request(#[from] reqwest::Error),
}

async fn fetch_json(client: &reqwest::Client, bld: &str, params: &[(&str, &str)]) -> Result<serde_json::Value, FetchError> {
    let mut form = vec![("bld", bld)];
    form.extend_from_slice(params);
    let response = client
        .post(DATA_URL)
        .header("User-Agent", USER_AGENT)
        .header("Referer", REFERER)
        .header("X-Requested-With", "XMLHttpRequest")
        .form(&form)
        .send()
        .await?;
    Ok(response.json().await?)
}

/// `[12001] 전종목 시세`: 가격, 거래대금, 시가총액, 상장주식수.
pub async fn daily_quotes(client: &reqwest::Client, date: &str, market: Market) -> Result<Vec<RawPriceRow>, FetchError> {
    let value = fetch_json(
        client,
        "dbms/MDC/STAT/standard/MDCSTAT01501",
        &[("mktId", market.mkt_id()), ("trdDd", date)],
    )
    .await?;
    let parsed: PriceResponse = serde_json::from_value(value).unwrap_or(PriceResponse { out_block_1: Vec::new() });
    Ok(parsed.out_block_1)
}

/// `[12025] 업종별 분류 현황`: 종목이 속한 업종명.
pub async fn sector_classification(client: &reqwest::Client, date: &str, market: Market) -> Result<Vec<RawSectorRow>, FetchError> {
    let value = fetch_json(
        client,
        "dbms/MDC/STAT/standard/MDCSTAT03901",
        &[("trdDd", date), ("mktId", market.mkt_id())],
    )
    .await?;
    let parsed: SectorResponse = serde_json::from_value(value).unwrap_or(SectorResponse { block1: Vec::new() });
    Ok(parsed.block1)
}

/// `[12010] 투자자별 순매수상위종목`: 하루를 `strtDd`/`endDd`에 같이 넣어 하루치만 받는다.
pub async fn investor_net_purchases(
    client: &reqwest::Client,
    date: &str,
    market: Market,
    investor: Investor,
) -> Result<Vec<RawFlowRow>, FetchError> {
    let value = fetch_json(
        client,
        "dbms/MDC/STAT/standard/MDCSTAT02401",
        &[("strtDd", date), ("endDd", date), ("mktId", market.mkt_id()), ("invstTpCd", investor.code())],
    )
    .await?;
    let parsed: FlowResponse = serde_json::from_value(value).unwrap_or(FlowResponse { output: Vec::new() });
    Ok(parsed.output)
}
