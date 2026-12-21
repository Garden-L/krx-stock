#!/usr/bin/env bash
# data.krx.co.kr 계정을 .env에 저장한다. kcs-api/scripts/set-service-key.sh와 같은 방식이다.
set -euo pipefail

if (( $# > 1 )); then
  printf 'Usage: %s [path/to/.env]\n' "$0" >&2
  exit 2
fi

destination="${1:-.env}"
if [[ -e "$destination" || -L "$destination" ]]; then
  printf '%s already exists; edit it directly to preserve its contents.\n' "$destination" >&2
  exit 1
fi

read_field() {
  local prompt="$1" value
  if [[ -t 0 ]]; then
    IFS= read -r -p "$prompt" value
    printf '%s' "$value"
  else
    IFS= read -r value
    printf '%s' "$value"
  fi
}

read_secret() {
  local prompt="$1" value
  if [[ -t 0 ]]; then
    IFS= read -r -s -p "$prompt" value
    printf '\n' >&2
    printf '%s' "$value"
  else
    IFS= read -r value
    printf '%s' "$value"
  fi
}

id="$(read_field 'KRX 아이디: ')"
pw="$(read_secret 'KRX 비밀번호: ')"

if [[ -z "$id" || -z "$pw" ]]; then
  printf '아이디와 비밀번호를 모두 입력해야 합니다.\n' >&2
  exit 1
fi
for value in "$id" "$pw"; do
  if [[ "$value" =~ [[:space:]] || "$value" == *"'"* || "$value" == *'\'* ]]; then
    printf '아이디와 비밀번호에는 공백, 따옴표, 백슬래시를 쓸 수 없습니다.\n' >&2
    exit 1
  fi
done

umask 077
# 따옴표를 붙이지 않는다: docker run --env-file은 셸이 아니라서 따옴표를 벗기지
# 않고 값의 일부로 그대로 전달한다. 위에서 이미 공백·따옴표·백슬래시를 막았으므로
# 따옴표 없이 써도 안전하다.
(set -o noclobber; {
  printf 'KRX_ID=%s\n' "$id"
  printf 'KRX_PW=%s\n' "$pw"
} > "$destination")
printf '%s에 저장했습니다.\n' "$destination"
