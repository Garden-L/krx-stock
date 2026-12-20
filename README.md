# krx-stock

KRX(`data.krx.co.kr`) 하루치 전종목 시세·투자자별 매매·업종별 수급을 CSV 두 개로 받는 Rust 도구다. 공식 Open API가 아니라 KRX 통계 화면이 내부적으로 쓰는 조회를 그대로 따라가므로, 로그인한 세션이 필요하고 KRX가 화면을 바꾸면 깨질 수 있다.

## 받는 데이터

- `data/<날짜>-stocks.csv`: 코스피·코스닥 종목 × 투자자(개인·외국인·기타외국인·기관합계·기타법인·금융투자·보험·투신·사모·은행·기타금융·연기금)별 시가·고가·저가·종가·등락률·거래량·거래대금·시가총액·상장주식수·매수/매도/순매수(수량·금액)·발행주식 대비 비율
- `data/<날짜>-sectors.csv`: 시장 × 업종 × 투자자별 매수·매도·순매수 금액 합계, 시가총액 대비 순매수 비율

비율의 분모는 KRX가 내려주는 `상장주식수`(발행한 주식 전체, 대주주·자사주를 따로 빼지 않는다)다. `기관합계`는 금융투자~연기금의 합이므로 투자자 행끼리 더하면 안 된다. 업종 비교는 종목마다 주가가 달라 수량이 아니라 금액을 시가총액과 맞춰 쓴다.

## 계정 준비

data.krx.co.kr 회원 계정이 필요하다(증권사 계좌는 필요 없다). 비밀번호를 채팅이나 커맨드라인 인수로 직접 넘기지 않는다.

```sh
scripts/set-krx-credentials.sh   # 현재 디렉터리에 .env를 만든다(Git 제외)
```

## 실행

```sh
docker build -t krx-stock .
mkdir -p data
docker run --rm --env-file .env --user "$(id -u):$(id -g)" -v "$PWD/data:/data" -w /data krx-stock 20261218
```

날짜는 `YYYYMMDD`이고, 장이 열렸던 날이어야 한다(거래량이 전부 0인 날은 휴장일로 보고 오류로 끝난다). `--out <디렉터리>` 옵션으로 저장 위치를 바꿀 수 있다.

## 로컬 빌드 (Cargo가 없는 환경)

```sh
docker run --rm -v "$PWD:/app" -w /app rust:1.91-bookworm cargo build --release
docker run --rm -v "$PWD:/app" -w /app rust:1.91-bookworm cargo test
```

`cargo test`는 고정된 입력(fixture)만 쓰는 단위 테스트다. 실제 KRX 로그인과 조회는 `tests/live_collect.rs`에서 `#[ignore]` 처리되어 있고, `KRX_ID`, `KRX_PW`, `KRX_TEST_DATE`(실제 개장일 `YYYYMMDD`)를 설정한 뒤 `cargo test --test live_collect -- --ignored`로만 돌아간다.

## 알려진 한계

- 비공식 수집이라 로그인 흐름이나 조회 형식이 바뀌면 멈춘다. 투자자 응답이나 업종 분류 응답이 비어 있으면(로그인 실패를 포함) 조용히 0으로 채우지 않고 오류로 끝낸다.
- 아직 `trade-database`/`trade-server`/`trade-frontend`에는 연결하지 않았다. 지금은 CSV 파일만 만든다.
- 장중 추정치가 아니라 장 마감 후 확정치만 대상으로 한다.
