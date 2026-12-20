//! KRX는 숫자를 쉼표가 들어간 문자열로 보내고, 빈 값이나 0은 `"-"` 하나로 보낸다.
//! 두 파서는 그 표기를 정수·실수로 되돌린다.

use thiserror::Error;

#[derive(Debug, Error)]
#[error("'{raw}'을(를) 숫자로 읽을 수 없습니다")]
pub struct NumberError {
    raw: String,
}

fn is_blank(trimmed: &str) -> bool {
    trimmed.is_empty() || trimmed == "-"
}

/// `"1,234"`, `"-234"`, `"-"`(빈 값) 형태를 정수로 읽는다.
pub fn parse_int(raw: &str) -> Result<i64, NumberError> {
    let trimmed = raw.trim();
    if is_blank(trimmed) {
        return Ok(0);
    }
    let cleaned: String = trimmed.chars().filter(|c| *c != ',').collect();
    cleaned.parse::<i64>().map_err(|_| NumberError { raw: raw.to_owned() })
}

/// `"1,234.5"`, `"-0.21"`, `"-"`(빈 값) 형태를 실수로 읽는다.
pub fn parse_decimal(raw: &str) -> Result<f64, NumberError> {
    let trimmed = raw.trim();
    if is_blank(trimmed) {
        return Ok(0.0);
    }
    let cleaned: String = trimmed.chars().filter(|c| *c != ',').collect();
    cleaned.parse::<f64>().map_err(|_| NumberError { raw: raw.to_owned() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_comma_grouped_integers() {
        assert_eq!(parse_int("1,234,567").unwrap(), 1_234_567);
    }

    #[test]
    fn parses_negative_integers() {
        assert_eq!(parse_int("-1,234").unwrap(), -1_234);
    }

    #[test]
    fn blank_marker_is_zero() {
        assert_eq!(parse_int("-").unwrap(), 0);
        assert_eq!(parse_int("").unwrap(), 0);
        assert_eq!(parse_decimal("-").unwrap(), 0.0);
    }

    #[test]
    fn parses_signed_decimals() {
        assert_eq!(parse_decimal("-0.21").unwrap(), -0.21);
        assert_eq!(parse_decimal("1,234.5").unwrap(), 1234.5);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_int("abc").is_err());
    }
}
