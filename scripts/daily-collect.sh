#!/usr/bin/env bash
# 매일 한 번, 오늘 날짜(이 서버의 로컬 시간대 기준) 데이터를 받는다.
# cron처럼 비대화형으로 돌아가므로 경로를 모두 절대경로로 쓴다.
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
data_dir="$repo_dir/data"
log_file="$repo_dir/scripts/daily-collect.log"
lock_file="$repo_dir/scripts/daily-collect.lock"

mkdir -p "$data_dir"
log() { printf '%s %s\n' "$(date '+%F %T %Z')" "$1" >> "$log_file"; }

# cron이 떠드는 메일을 만들지 않도록, 이 스크립트의 모든 출력을 로그 파일로 보낸다.
exec >> "$log_file" 2>&1

exec 9>"$lock_file"
if ! flock -n 9; then
  log "이미 다른 수집이 실행 중이라 건너뜀"
  exit 0
fi

date_str="$(date +%Y%m%d)"
log "시작: $date_str"

output="$(docker run --rm --env-file "$repo_dir/.env" \
  --user "$(id -u):$(id -g)" \
  -v "$data_dir:/data" -w /data \
  krx-stock:latest "$date_str" --out /data/data 2>&1)" && status=0 || status=$?

printf '%s\n' "$output" >> "$log_file"

if (( status == 0 )); then
  log "완료: $date_str"
  exit 0
fi

if grep -q '휴장일로 보입니다' <<< "$output"; then
  log "휴장일로 보여 건너뜀: $date_str"
  exit 0
fi

log "실패($status): $date_str"
exit "$status"
