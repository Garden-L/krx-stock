//! `data.krx.co.kr` 로그인. KRX 투자자별 매매 데이터는 로그인한 세션에만 내려온다.
//!
//! 흐름은 다음과 같다(공식 API가 아니라 웹 화면을 그대로 따라간 것이다):
//! 1. `GET` 로그인 페이지 → 초기 `JSESSIONID` 발급
//! 2. `GET` 로그인 iframe → 세션 초기화
//! 3. `POST` 로그인 처리 → 성공하면 세션이 인증된 상태로 바뀐다
//! 4. 중복 로그인(`CD011`)이면 `skipDup=Y`를 붙여 한 번 더 보낸다

use thiserror::Error;

const LOGIN_PAGE: &str = "https://data.krx.co.kr/contents/MDC/COMS/client/MDCCOMS001.cmd";
const LOGIN_JSP: &str = "https://data.krx.co.kr/contents/MDC/COMS/client/view/login.jsp?site=mdc";
const LOGIN_URL: &str = "https://data.krx.co.kr/contents/MDC/COMS/client/MDCCOMS001D1.cmd";
pub(crate) const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Debug, Error)]
pub enum LoginError {
    #[error("KRX 요청 실패: {0}")]
    Request(#[from] reqwest::Error),
    #[error("KRX 로그인 실패: 아이디 또는 비밀번호를 확인하세요 (코드 {code}: {message})")]
    Rejected { code: String, message: String },
    #[error("KRX 비밀번호 변경이 필요합니다. https://www.krx.co.kr 에서 변경한 뒤 다시 시도하세요 ({message})")]
    PasswordChangeRequired { message: String },
    /// 응답은 받았지만 `_error_code` 필드가 없거나 비어 있었다. 세션 상태가
    /// 평소와 달라(예: 이미 로그인된 쿠키를 들고 다시 요청) KRX가 다른 모양의
    /// 응답을 준 경우로 보인다. 원문을 남겨 다음에 바로 원인을 볼 수 있게 한다.
    #[error("KRX 로그인 응답을 이해하지 못했습니다 (원문 일부: {body_excerpt})")]
    UnexpectedResponse { body_excerpt: String },
}

#[derive(Debug, Default, serde::Deserialize)]
struct LoginResponse {
    #[serde(rename = "_error_code", default)]
    error_code: String,
    #[serde(rename = "_error_message", default)]
    error_message: String,
}

fn excerpt(body: &str) -> String {
    body.chars().take(300).collect()
}

async fn post_login(client: &reqwest::Client, id: &str, password: &str, skip_dup: bool) -> Result<LoginResponse, LoginError> {
    let mut form = vec![
        ("mbrNm", ""),
        ("telNo", ""),
        ("di", ""),
        ("certType", ""),
        ("mbrId", id),
        ("pw", password),
    ];
    if skip_dup {
        form.push(("skipDup", "Y"));
    }
    let response = client
        .post(LOGIN_URL)
        .header("User-Agent", USER_AGENT)
        .header("Referer", LOGIN_PAGE)
        .form(&form)
        .send()
        .await?;
    let body = response.text().await?;
    let parsed: LoginResponse = serde_json::from_str(&body).unwrap_or_default();
    if parsed.error_code.is_empty() {
        return Err(LoginError::UnexpectedResponse { body_excerpt: excerpt(&body) });
    }
    Ok(parsed)
}

/// `client`에 로그인 쿠키를 심는다. `client`는 쿠키 저장소(`cookie_store(true)`)가
/// 켜져 있어야 하고, 이후 모든 데이터 조회에 같은 `client`를 재사용해야 한다.
pub async fn login(client: &reqwest::Client, id: &str, password: &str) -> Result<(), LoginError> {
    client.get(LOGIN_PAGE).header("User-Agent", USER_AGENT).send().await?;
    client
        .get(LOGIN_JSP)
        .header("User-Agent", USER_AGENT)
        .header("Referer", LOGIN_PAGE)
        .send()
        .await?;

    let mut result = post_login(client, id, password, false).await?;
    if result.error_code == "CD011" {
        result = post_login(client, id, password, true).await?;
    }

    match result.error_code.as_str() {
        "CD001" => Ok(()),
        "CD010" => Err(LoginError::PasswordChangeRequired { message: result.error_message }),
        code => Err(LoginError::Rejected { code: code.to_owned(), message: result.error_message }),
    }
}
