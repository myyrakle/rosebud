#!/usr/bin/env bash
# 화면 파일(templates/, assets/)이 외부에서 무언가를 불러오는지 검사한다.
# rosebud 는 실행 중 라우터 말고는 접속하지 않는다. 브라우저 쪽은 서버가 붙이는 CSP(default-src 'self')가 한 번 더 막는다.
set -euo pipefail
cd "$(dirname "$0")/.."
fail=0

# HTML 템플릿: 외부 script/link/img/iframe/form 등
if grep -RInoE '(src|href|action|poster|data|hx-(get|post|put|patch|delete))[[:space:]]*=[[:space:]]*["'\'']?(https?:)?//' templates; then
  echo "error: 템플릿이 외부 리소스를 불러온다" >&2; fail=1
fi
# CSS: 외부 url(), @import
if grep -RInoE '(url\(\s*["'\'']?(https?:)?//|@import\s+(url\()?\s*["'\'']?(https?:)?//)' assets --include='*.css'; then
  echo "error: CSS 가 외부 리소스를 불러온다" >&2; fail=1
fi
# JS·SVG: 절대 주소(외부 접속 가능성). htmx 를 포함한 모든 JS 에 http(s) 주소가 없어야 한다.
if grep -RInoE 'https?://[A-Za-z0-9.-]+' assets --include='*.js' --include='*.svg' | grep -vE 'http://www\.w3\.org$'; then
  echo "error: JS/SVG 에 외부 주소가 있다" >&2; fail=1
fi

[ "$fail" -eq 0 ] && echo "ok: templates/, assets/ 에 외부 리소스 로드 없음"
exit "$fail"
