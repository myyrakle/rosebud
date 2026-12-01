#!/usr/bin/env bash
# 빌드한 화면(web/dist)이 외부에서 무언가를 불러오는지 검사한다. rosebud 는 실행 중 라우터 말고는 접속하지 않는다.
# 브라우저 쪽은 서버가 붙이는 CSP(default-src 'self')가 한 번 더 막는다.
set -euo pipefail
dist="${1:-web/dist}"
fail=0

# HTML: 외부 script/link/img/iframe 등
if grep -RInoE '(src|href|action|poster|data)=["'\'']?(https?:)?//' "$dist" --include='*.html'; then
  echo "error: HTML 이 외부 리소스를 불러온다" >&2; fail=1
fi
# CSS: 외부 url(), @import
if grep -RInoE '(url\(\s*["'\'']?(https?:)?//|@import\s+(url\()?\s*["'\'']?(https?:)?//)' "$dist" --include='*.css'; then
  echo "error: CSS 가 외부 리소스를 불러온다" >&2; fail=1
fi
# JS: 외부 주소로 동적 import·fetch·스크립트 삽입
if grep -RInoE '(import\(\s*["'\'']https?://|fetch\(\s*["'\'']https?://|\.src\s*=\s*["'\'']https?://)' "$dist" --include='*.js'; then
  echo "error: JS 가 외부 주소를 불러온다" >&2; fail=1
fi

[ "$fail" -eq 0 ] && echo "ok: $dist 에 외부 리소스 로드 없음"
exit "$fail"
