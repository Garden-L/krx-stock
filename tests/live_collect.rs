//! KRX_ID, KRX_PW, KRX_TEST_DATE(YYYYMMDD, 실제 개장일)를 설정하고
//! `cargo test --test live_collect -- --ignored`로 실행한다.
//! 실제 KRX 로그인과 세 가지 조회를 모두 거치므로 네트워크와 유효한 계정이 필요하다.

#[tokio::test]
#[ignore = "requires KRX_ID, KRX_PW, KRX_TEST_DATE and calls the live data.krx.co.kr site"]
async fn logs_in_and_collects_one_trading_day() {
    let id = std::env::var("KRX_ID").expect("KRX_ID is required");
    let password = std::env::var("KRX_PW").expect("KRX_PW is required");
    let date = std::env::var("KRX_TEST_DATE").expect("KRX_TEST_DATE=YYYYMMDD is required");

    let client = krx_stock::build_client().expect("client");
    krx_stock::auth::login(&client, &id, &password).await.expect("login");

    let delay = std::time::Duration::from_millis(krx_stock::DEFAULT_REQUEST_DELAY_MS);
    let (stocks, sectors) = krx_stock::collect_date(&client, &date, delay).await.expect("collect");
    println!("stocks: {} rows, sectors: {} rows", stocks.len(), sectors.len());
    assert!(!stocks.is_empty());
    assert!(!sectors.is_empty());

    let samsung = stocks.iter().find(|r| r.ticker == "005930" && r.investor == "외국인");
    assert!(samsung.is_some(), "005930(삼성전자) 외국인 행이 있어야 합니다");
}
