use std::path::PathBuf;

use anyhow::{Context, Result, bail};

fn is_trading_date(value: &str) -> bool {
    value.len() == 8 && value.bytes().all(|b| b.is_ascii_digit())
}

fn parse_args() -> Result<(String, PathBuf)> {
    let mut args = std::env::args().skip(1);
    let date = args.next().context("사용법: krx-stock <YYYYMMDD> [--out <디렉터리>]")?;
    if !is_trading_date(&date) {
        bail!("날짜는 YYYYMMDD 형식이어야 합니다 (받은 값: {date})");
    }
    let mut out = PathBuf::from("data");
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--out" => out = PathBuf::from(args.next().context("--out 뒤에 디렉터리 경로가 필요합니다")?),
            other => bail!("알 수 없는 옵션: {other}"),
        }
    }
    Ok((date, out))
}

#[tokio::main]
async fn main() -> Result<()> {
    let (date, out) = parse_args()?;
    let id = std::env::var("KRX_ID").context("KRX_ID 환경 변수가 필요합니다 (data.krx.co.kr 회원 계정)")?;
    let password = std::env::var("KRX_PW").context("KRX_PW 환경 변수가 필요합니다 (data.krx.co.kr 회원 계정)")?;

    let client = krx_stock::build_client().context("HTTP 클라이언트를 만들지 못했습니다")?;
    krx_stock::auth::login(&client, &id, &password)
        .await
        .context("KRX 로그인에 실패했습니다")?;

    let (stocks, sectors) = krx_stock::collect_date(&client, &date)
        .await
        .with_context(|| format!("{date} 데이터를 모으지 못했습니다"))?;

    std::fs::create_dir_all(&out).with_context(|| format!("{} 디렉터리를 만들지 못했습니다", out.display()))?;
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
