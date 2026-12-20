//! CSV 쓰기. 엑셀에서 한글이 깨지지 않도록 UTF-8 BOM을 앞에 붙인다.

use std::io::Write;
use std::path::Path;

use crate::collect::{SectorRow, StockRow};

fn percent(value: Option<f64>) -> String {
    value.map(|v| format!("{v:.4}")).unwrap_or_default()
}

fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let partial = path.with_extension("partial");
    {
        let mut file = std::fs::File::create(&partial)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    std::fs::rename(&partial, path)
}

pub fn write_stocks_csv(path: &Path, rows: &[StockRow]) -> anyhow::Result<()> {
    let mut writer = csv::Writer::from_writer(vec![0xEF, 0xBB, 0xBF]);
    writer.write_record([
        "시장", "티커", "종목명", "업종명", "시가", "고가", "저가", "종가", "등락률", "거래량", "거래대금",
        "시가총액", "상장주식수", "투자자", "매수거래량", "매도거래량", "순매수거래량", "매수거래대금",
        "매도거래대금", "순매수거래대금", "순매수_발행주식대비(%)", "매수_발행주식대비(%)",
    ])?;
    for row in rows {
        writer.write_record(&[
            row.market.to_owned(),
            row.ticker.clone(),
            row.name.clone(),
            row.sector.clone(),
            row.open.to_string(),
            row.high.to_string(),
            row.low.to_string(),
            row.close.to_string(),
            format!("{:.2}", row.change_pct),
            row.volume.to_string(),
            row.value.to_string(),
            row.market_cap.to_string(),
            row.listed_shares.to_string(),
            row.investor.to_owned(),
            row.buy_volume.to_string(),
            row.sell_volume.to_string(),
            row.net_volume.to_string(),
            row.buy_value.to_string(),
            row.sell_value.to_string(),
            row.net_value.to_string(),
            percent(row.net_vs_listed_pct),
            percent(row.buy_vs_listed_pct),
        ])?;
    }
    write_atomically(path, &writer.into_inner()?)?;
    Ok(())
}

pub fn write_sectors_csv(path: &Path, rows: &[SectorRow]) -> anyhow::Result<()> {
    let mut writer = csv::Writer::from_writer(vec![0xEF, 0xBB, 0xBF]);
    writer.write_record([
        "시장", "업종명", "투자자", "매수거래대금", "매도거래대금", "순매수거래대금", "시가총액",
        "순매수_시가총액대비(%)",
    ])?;
    for row in rows {
        writer.write_record(&[
            row.market.to_owned(),
            row.sector.clone(),
            row.investor.to_owned(),
            row.buy_value.to_string(),
            row.sell_value.to_string(),
            row.net_value.to_string(),
            row.market_cap.to_string(),
            percent(row.net_vs_cap_pct),
        ])?;
    }
    write_atomically(path, &writer.into_inner()?)?;
    Ok(())
}
