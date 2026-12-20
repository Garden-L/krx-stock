//! 시장·투자자 구분과, KRX가 그대로 돌려주는 원시 행(raw row) 타입.

use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Market {
    Kospi,
    Kosdaq,
}

impl Market {
    pub const ALL: [Market; 2] = [Market::Kospi, Market::Kosdaq];

    /// KRX 요청 파라미터 `mktId` 값.
    pub fn mkt_id(self) -> &'static str {
        match self {
            Market::Kospi => "STK",
            Market::Kosdaq => "KSQ",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Market::Kospi => "KOSPI",
            Market::Kosdaq => "KOSDAQ",
        }
    }
}

/// KRX 투자자 구분 코드. `기관합계`는 금융투자~연기금의 합이므로
/// 수급을 집계할 때 다른 투자자 행과 더하면 안 된다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Investor {
    Individual,
    Foreign,
    OtherForeign,
    InstitutionTotal,
    OtherCorporation,
    FinancialInvestment,
    Insurance,
    Trust,
    PrivateEquity,
    Bank,
    OtherFinancial,
    Pension,
}

impl Investor {
    /// `collect()`가 조회하는 투자자 순서. 화면·CSV에 그대로 노출된다.
    pub const ALL: [Investor; 12] = [
        Investor::Individual,
        Investor::Foreign,
        Investor::OtherForeign,
        Investor::InstitutionTotal,
        Investor::OtherCorporation,
        Investor::FinancialInvestment,
        Investor::Insurance,
        Investor::Trust,
        Investor::PrivateEquity,
        Investor::Bank,
        Investor::OtherFinancial,
        Investor::Pension,
    ];

    /// KRX 요청 파라미터 `invstTpCd` 값.
    pub fn code(self) -> &'static str {
        match self {
            Investor::FinancialInvestment => "1000",
            Investor::Insurance => "2000",
            Investor::Trust => "3000",
            Investor::PrivateEquity => "3100",
            Investor::Bank => "4000",
            Investor::OtherFinancial => "5000",
            Investor::Pension => "6000",
            Investor::InstitutionTotal => "7050",
            Investor::OtherCorporation => "7100",
            Investor::Individual => "8000",
            Investor::Foreign => "9000",
            Investor::OtherForeign => "9001",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Investor::Individual => "개인",
            Investor::Foreign => "외국인",
            Investor::OtherForeign => "기타외국인",
            Investor::InstitutionTotal => "기관합계",
            Investor::OtherCorporation => "기타법인",
            Investor::FinancialInvestment => "금융투자",
            Investor::Insurance => "보험",
            Investor::Trust => "투신",
            Investor::PrivateEquity => "사모",
            Investor::Bank => "은행",
            Investor::OtherFinancial => "기타금융",
            Investor::Pension => "연기금",
        }
    }
}

/// `[12001] 전종목 시세`(`dbms/MDC/STAT/standard/MDCSTAT01501`) 응답 한 행.
/// 가격·거래대금과 `시가총액`·`상장주식수`를 함께 담고 있다.
#[derive(Debug, Clone, Deserialize)]
pub struct RawPriceRow {
    #[serde(rename = "ISU_SRT_CD")]
    pub ticker: String,
    #[serde(rename = "ISU_ABBRV")]
    pub name: String,
    #[serde(rename = "TDD_OPNPRC")]
    pub open: String,
    #[serde(rename = "TDD_HGPRC")]
    pub high: String,
    #[serde(rename = "TDD_LWPRC")]
    pub low: String,
    #[serde(rename = "TDD_CLSPRC")]
    pub close: String,
    #[serde(rename = "FLUC_RT")]
    pub change_pct: String,
    #[serde(rename = "ACC_TRDVOL")]
    pub volume: String,
    #[serde(rename = "ACC_TRDVAL")]
    pub value: String,
    #[serde(rename = "MKTCAP")]
    pub market_cap: String,
    #[serde(rename = "LIST_SHRS")]
    pub listed_shares: String,
}

#[derive(Debug, Deserialize)]
pub struct PriceResponse {
    #[serde(rename = "OutBlock_1")]
    pub out_block_1: Vec<RawPriceRow>,
}

/// `[12025] 업종별 분류 현황`(`dbms/MDC/STAT/standard/MDCSTAT03901`) 응답 한 행.
#[derive(Debug, Clone, Deserialize)]
pub struct RawSectorRow {
    #[serde(rename = "ISU_SRT_CD")]
    pub ticker: String,
    #[serde(rename = "IDX_IND_NM")]
    pub sector: String,
}

#[derive(Debug, Deserialize)]
pub struct SectorResponse {
    pub block1: Vec<RawSectorRow>,
}

/// `[12010] 투자자별 순매수상위종목`(`dbms/MDC/STAT/standard/MDCSTAT02401`) 응답 한 행.
/// `ASK`는 매도, `BID`는 매수를 가리킨다(KRX 원문 표기).
#[derive(Debug, Clone, Deserialize)]
pub struct RawFlowRow {
    #[serde(rename = "ISU_SRT_CD")]
    pub ticker: String,
    #[serde(rename = "BID_TRDVOL")]
    pub buy_volume: String,
    #[serde(rename = "ASK_TRDVOL")]
    pub sell_volume: String,
    #[serde(rename = "NETBID_TRDVOL")]
    pub net_volume: String,
    #[serde(rename = "BID_TRDVAL")]
    pub buy_value: String,
    #[serde(rename = "ASK_TRDVAL")]
    pub sell_value: String,
    #[serde(rename = "NETBID_TRDVAL")]
    pub net_value: String,
}

#[derive(Debug, Deserialize)]
pub struct FlowResponse {
    pub output: Vec<RawFlowRow>,
}
