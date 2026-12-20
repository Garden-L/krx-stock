//! 원시 응답을 종목별·업종별 행으로 조립한다. 네트워크 호출이 없어
//! 고정된 입력(fixture)만으로 단위 테스트를 돌릴 수 있다.

use std::collections::BTreeMap;

use thiserror::Error;

use crate::model::{Investor, Market, RawFlowRow, RawPriceRow, RawSectorRow};
use crate::number::{NumberError, parse_decimal, parse_int};

#[derive(Debug, Error)]
pub enum AssembleError {
    #[error("{market} {date}: 거래량이 0입니다 (휴장일로 보입니다)")]
    Holiday { market: &'static str, date: String },
    #[error("{market} {date} {investor}: 매매 데이터가 비어 있습니다 (로그인 실패나 KRX 응답 변경을 의심해야 합니다)")]
    EmptyInvestorResponse {
        market: &'static str,
        date: String,
        investor: &'static str,
    },
    #[error("KRX 응답의 숫자 필드를 읽지 못했습니다: {0}")]
    Number(#[from] NumberError),
}

#[derive(Debug, Clone, PartialEq)]
pub struct StockRow {
    pub market: &'static str,
    pub ticker: String,
    pub name: String,
    pub sector: String,
    pub open: i64,
    pub high: i64,
    pub low: i64,
    pub close: i64,
    pub change_pct: f64,
    pub volume: i64,
    pub value: i64,
    pub market_cap: i64,
    pub listed_shares: i64,
    pub investor: &'static str,
    pub buy_volume: i64,
    pub sell_volume: i64,
    pub net_volume: i64,
    pub buy_value: i64,
    pub sell_value: i64,
    pub net_value: i64,
    /// 순매수거래량 / 상장주식수 * 100. 상장주식수가 0 이하이면 계산하지 않는다.
    pub net_vs_listed_pct: Option<f64>,
    /// 매수거래량 / 상장주식수 * 100.
    pub buy_vs_listed_pct: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SectorRow {
    pub market: &'static str,
    pub sector: String,
    pub investor: &'static str,
    pub buy_value: i64,
    pub sell_value: i64,
    pub net_value: i64,
    pub market_cap: i64,
    /// 순매수거래대금 / 시가총액 * 100. 종목마다 주가가 달라 수량 대신 금액을 쓴다.
    pub net_vs_cap_pct: Option<f64>,
}

struct PriceInfo {
    name: String,
    open: i64,
    high: i64,
    low: i64,
    close: i64,
    change_pct: f64,
    volume: i64,
    value: i64,
    market_cap: i64,
    listed_shares: i64,
}

fn ratio(numerator: i64, denominator: i64) -> Option<f64> {
    (denominator > 0).then(|| numerator as f64 / denominator as f64 * 100.0)
}

/// 한 시장(코스피 또는 코스닥) 하루치 원시 행을 종목×투자자 행으로 조립한다.
///
/// `flows_by_investor`는 [`crate::model::Investor::ALL`]과 같은 순서로,
/// 각 투자자의 `투자자별_순매수상위종목` 응답을 담아야 한다.
pub fn assemble_market(
    market: Market,
    date: &str,
    prices: &[RawPriceRow],
    sectors: &[RawSectorRow],
    flows_by_investor: &[(Investor, Vec<RawFlowRow>)],
) -> Result<Vec<StockRow>, AssembleError> {
    let mut price_by_ticker: BTreeMap<&str, PriceInfo> = BTreeMap::new();
    let mut total_volume: i64 = 0;
    for row in prices {
        let info = PriceInfo {
            name: row.name.clone(),
            open: parse_int(&row.open)?,
            high: parse_int(&row.high)?,
            low: parse_int(&row.low)?,
            close: parse_int(&row.close)?,
            change_pct: parse_decimal(&row.change_pct)?,
            volume: parse_int(&row.volume)?,
            value: parse_int(&row.value)?,
            market_cap: parse_int(&row.market_cap)?,
            listed_shares: parse_int(&row.listed_shares)?,
        };
        total_volume += info.volume;
        price_by_ticker.insert(row.ticker.as_str(), info);
    }
    if total_volume == 0 {
        return Err(AssembleError::Holiday {
            market: market.label(),
            date: date.to_owned(),
        });
    }

    let mut sector_by_ticker: BTreeMap<&str, &str> = BTreeMap::new();
    for row in sectors {
        sector_by_ticker.insert(row.ticker.as_str(), row.sector.as_str());
    }

    let mut rows = Vec::with_capacity(price_by_ticker.len() * flows_by_investor.len());
    for (investor, flows) in flows_by_investor {
        if flows.is_empty() {
            // pykrx로 이 수집기를 처음 만들 때, 로그인 실패나 KRX 응답 변경이
            // 조용히 빈 표를 돌려주는 경우를 겪었다. 거래가 있던 날 투자자 구분
            // 하나가 통째로 비는 것은 정상 상황이 아니라고 보고 바로 멈춘다.
            return Err(AssembleError::EmptyInvestorResponse {
                market: market.label(),
                date: date.to_owned(),
                investor: investor.label(),
            });
        }
        let mut flow_by_ticker: BTreeMap<&str, &RawFlowRow> = BTreeMap::new();
        for row in flows {
            flow_by_ticker.insert(row.ticker.as_str(), row);
        }

        for (ticker, info) in &price_by_ticker {
            let flow = flow_by_ticker.get(ticker);
            let buy_volume = flow.map(|f| parse_int(&f.buy_volume)).transpose()?.unwrap_or(0);
            let sell_volume = flow.map(|f| parse_int(&f.sell_volume)).transpose()?.unwrap_or(0);
            let net_volume = flow.map(|f| parse_int(&f.net_volume)).transpose()?.unwrap_or(0);
            let buy_value = flow.map(|f| parse_int(&f.buy_value)).transpose()?.unwrap_or(0);
            let sell_value = flow.map(|f| parse_int(&f.sell_value)).transpose()?.unwrap_or(0);
            let net_value = flow.map(|f| parse_int(&f.net_value)).transpose()?.unwrap_or(0);

            rows.push(StockRow {
                market: market.label(),
                ticker: (*ticker).to_owned(),
                name: info.name.clone(),
                sector: sector_by_ticker.get(ticker).map(|s| s.to_string()).unwrap_or_else(|| "미분류".to_owned()),
                open: info.open,
                high: info.high,
                low: info.low,
                close: info.close,
                change_pct: info.change_pct,
                volume: info.volume,
                value: info.value,
                market_cap: info.market_cap,
                listed_shares: info.listed_shares,
                investor: investor.label(),
                buy_volume,
                sell_volume,
                net_volume,
                buy_value,
                sell_value,
                net_value,
                net_vs_listed_pct: ratio(net_volume, info.listed_shares),
                buy_vs_listed_pct: ratio(buy_volume, info.listed_shares),
            });
        }
    }
    Ok(rows)
}

/// 시장 × 업종 × 투자자별 금액 합계. 같은 투자자 구분 안에서는 종목마다
/// 시가총액이 한 번씩만 더해지므로 비율 계산에 그대로 쓸 수 있다.
pub fn aggregate_sectors(rows: &[StockRow]) -> Vec<SectorRow> {
    struct Acc {
        buy_value: i64,
        sell_value: i64,
        net_value: i64,
        market_cap: i64,
    }

    let mut groups: BTreeMap<(&'static str, String, &'static str), Acc> = BTreeMap::new();
    for row in rows {
        let key = (row.market, row.sector.clone(), row.investor);
        let acc = groups.entry(key).or_insert(Acc { buy_value: 0, sell_value: 0, net_value: 0, market_cap: 0 });
        acc.buy_value += row.buy_value;
        acc.sell_value += row.sell_value;
        acc.net_value += row.net_value;
        acc.market_cap += row.market_cap;
    }

    let mut out: Vec<SectorRow> = groups
        .into_iter()
        .map(|((market, sector, investor), acc)| SectorRow {
            market,
            sector,
            investor,
            buy_value: acc.buy_value,
            sell_value: acc.sell_value,
            net_value: acc.net_value,
            market_cap: acc.market_cap,
            net_vs_cap_pct: ratio(acc.net_value, acc.market_cap),
        })
        .collect();

    out.sort_by(|a, b| {
        a.market
            .cmp(b.market)
            .then(a.investor.cmp(b.investor))
            .then(b.net_value.cmp(&a.net_value))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn price(ticker: &str, name: &str, volume: &str, listed_shares: &str, market_cap: &str) -> RawPriceRow {
        RawPriceRow {
            ticker: ticker.into(),
            name: name.into(),
            open: "100".into(),
            high: "110".into(),
            low: "90".into(),
            close: "105".into(),
            change_pct: "1.5".into(),
            volume: volume.into(),
            value: "1,000".into(),
            market_cap: market_cap.into(),
            listed_shares: listed_shares.into(),
        }
    }

    /// 거래량과 거래대금이 같은 비율이라고 가정한 가짜 매매 행(수량 10당 금액 100).
    fn flow(ticker: &str, buy_volume: &str, sell_volume: &str, net_volume: &str) -> RawFlowRow {
        let scale = |v: &str| (v.parse::<i64>().unwrap() * 10).to_string();
        RawFlowRow {
            ticker: ticker.into(),
            buy_value: scale(buy_volume),
            sell_value: scale(sell_volume),
            net_value: scale(net_volume),
            buy_volume: buy_volume.into(),
            sell_volume: sell_volume.into(),
            net_volume: net_volume.into(),
        }
    }

    #[test]
    fn ratio_uses_listed_shares_not_market_cap() {
        let prices = vec![price("000A", "에이", "100", "1000", "10000")];
        let sectors = vec![RawSectorRow { ticker: "000A".into(), sector: "화학".into() }];
        let flows = vec![(Investor::Foreign, vec![flow("000A", "50", "20", "30")])];

        let rows = assemble_market(Market::Kospi, "20261218", &prices, &sectors, &flows).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].net_vs_listed_pct, Some(3.0));
        assert_eq!(rows[0].buy_vs_listed_pct, Some(5.0));
    }

    #[test]
    fn untraded_ticker_for_an_investor_is_zero_not_missing() {
        let prices = vec![price("000A", "에이", "100", "1000", "10000"), price("000B", "비", "100", "1000", "10000")];
        let sectors = vec![];
        // 투자자 응답에 000B가 없다 = 그 투자자는 000B를 매매하지 않았다.
        let flows = vec![(Investor::Individual, vec![flow("000A", "50", "20", "30")])];

        let rows = assemble_market(Market::Kospi, "20261218", &prices, &sectors, &flows).unwrap();
        let b = rows.iter().find(|r| r.ticker == "000B").unwrap();
        assert_eq!(b.net_volume, 0);
        assert_eq!(b.net_vs_listed_pct, Some(0.0));
    }

    #[test]
    fn missing_sector_falls_back_to_uncategorized() {
        let prices = vec![price("000A", "에이", "100", "1000", "10000")];
        let flows = vec![(Investor::Individual, vec![flow("000A", "50", "20", "30")])];

        let rows = assemble_market(Market::Kospi, "20261218", &prices, &[], &flows).unwrap();
        assert_eq!(rows[0].sector, "미분류");
    }

    #[test]
    fn zero_listed_shares_yields_no_ratio() {
        let prices = vec![price("000A", "에이", "100", "0", "0")];
        let flows = vec![(Investor::Individual, vec![flow("000A", "50", "20", "30")])];

        let rows = assemble_market(Market::Kospi, "20261218", &prices, &[], &flows).unwrap();
        assert_eq!(rows[0].net_vs_listed_pct, None);
    }

    #[test]
    fn zero_total_volume_is_rejected_as_holiday() {
        let prices = vec![price("000A", "에이", "0", "1000", "10000")];
        let err = assemble_market(Market::Kospi, "20261219", &prices, &[], &[]).unwrap_err();
        assert!(matches!(err, AssembleError::Holiday { .. }));
    }

    #[test]
    fn empty_investor_response_is_rejected() {
        let prices = vec![price("000A", "에이", "100", "1000", "10000")];
        let flows = vec![(Investor::Foreign, vec![])];
        let err = assemble_market(Market::Kospi, "20261218", &prices, &[], &flows).unwrap_err();
        assert!(matches!(err, AssembleError::EmptyInvestorResponse { .. }));
    }

    #[test]
    fn unparseable_number_is_reported() {
        let mut bad = price("000A", "에이", "100", "1000", "10000");
        bad.close = "N/A".into();
        let err = assemble_market(Market::Kospi, "20261218", &[bad], &[], &[]).unwrap_err();
        assert!(matches!(err, AssembleError::Number(_)));
    }

    #[test]
    fn sector_totals_sum_once_per_ticker_per_investor() {
        let prices = vec![
            price("000A", "에이", "100", "1000", "10000"),
            price("000B", "비", "100", "1000", "20000"),
        ];
        let sectors = vec![
            RawSectorRow { ticker: "000A".into(), sector: "화학".into() },
            RawSectorRow { ticker: "000B".into(), sector: "화학".into() },
        ];
        let flows = vec![(
            Investor::Individual,
            vec![flow("000A", "50", "20", "30"), flow("000B", "50", "20", "30")],
        )];

        let rows = assemble_market(Market::Kospi, "20261218", &prices, &sectors, &flows).unwrap();
        let sectors = aggregate_sectors(&rows);
        assert_eq!(sectors.len(), 1);
        let row = &sectors[0];
        assert_eq!(row.net_value, 600);
        assert_eq!(row.market_cap, 30_000);
        assert_eq!(row.net_vs_cap_pct, Some(2.0));
    }

    #[test]
    fn sectors_sort_by_net_value_descending_within_investor() {
        let prices = vec![
            price("000A", "에이", "100", "1000", "10000"),
            price("000B", "비", "100", "1000", "10000"),
        ];
        let sectors = vec![
            RawSectorRow { ticker: "000A".into(), sector: "화학".into() },
            RawSectorRow { ticker: "000B".into(), sector: "전자".into() },
        ];
        let flows = vec![(
            Investor::Individual,
            vec![flow("000A", "10", "5", "5"), flow("000B", "90", "10", "80")],
        )];

        let rows = assemble_market(Market::Kospi, "20261218", &prices, &sectors, &flows).unwrap();
        let sectors = aggregate_sectors(&rows);
        assert_eq!(sectors[0].sector, "전자");
        assert_eq!(sectors[1].sector, "화학");
    }
}
