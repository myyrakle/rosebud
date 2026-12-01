# Design

선택한 방향: **C. 업계 표준(네트워크 관리 대시보드)을 높은 완성도로.** 라이트·다크 두 테마를 지원하고, 기본값은 OS 설정을 따른다(`localStorage.theme`, 기본 `system`. `assets/js/theme.js` 가 첫 화면 전에 적용). 테마 전환은 사이드바 아래 세그먼트(시스템 / 라이트 / 다크)에서 한다.

## Tokens (`assets/css/app.css`)

| 역할 | 라이트 | 다크 |
|---|---|---|
| background | #F4F5F7 | #0D1015 |
| card / popover | #FFFFFF | #151920 / #1A1F27 |
| foreground | #111827 | #E7EAEE |
| muted-foreground | #6B7280 | #8C95A3 |
| border | #E5E7EB | #252B34 |
| brand / primary | #2563EB | #5B93F8 / #4A86F7 |
| brand-soft | #E8EFFE | brand 14% |
| ok · warn · bad | #16A34A · #D97706 · #DC2626 | #3CC36F · #E9A23B · #F06A6A |
| *-soft (상태 배경) | 옅은 단색 | 상태색 13–14% |
| chart-1 / chart-2 | 다운로드 파랑 / 업로드 초록 | 같은 역할, 밝게 |

- 유틸리티 클래스(Tailwind 와 같은 이름의 부분집합, app.css 에 정의된 것만): `bg-brand`, `text-ok`, `bg-bad-soft` 등. 상태색은 상태에만 쓰고, 장식에 쓰지 않는다.
- 하드코딩 색(`emerald-500` 등)을 쓰지 않는다. 다크 테마가 어긋난다.

## Type
- 본문·제목: OS 기본 글꼴(맥 Apple SD Gothic Neo, 윈도 맑은 고딕, 리눅스 Noto Sans KR). 글꼴 파일은 넣지 않는다(바이너리를 가볍게).
- 측정값·주소: OS 고정폭 글꼴(`ui-monospace`, SF Mono, Menlo, Consolas)과 `tabular-nums`. 측정값·IP·MAC·키에만 쓰고 일반 문구에는 쓰지 않는다.
- 페이지 제목 `text-2xl font-bold`, 섹션 제목 `text-base font-bold`, 본문 14px.

## Surfaces
- 카드: `rounded-xl border bg-card shadow-(--shadow-card)`, 안쪽 여백 20px. 카드 안에 카드를 넣지 않는다.
- 사이드바: 흰(다크는 #11151B) 바탕, 파란 라우터 로고 블록 + 장비 이름 + 연결 상태 점. 현재 메뉴는 brand-soft 배경과 brand 글자.
- 상태 배지: 둥근 알약, `*-soft` 배경 + 상태색 글자 + 같은 색 점.

## Signature
- 개요의 **회선 연결도**: WAN 회선들이 라우터로 모이는 곡선. 사용 중 회선만 brand 색 점선으로 흐른다(`prefers-reduced-motion`이면 멈춤). 회선 왼쪽에 실시간 수신 속도를 표시한다.
- 트래픽 그래프: 다운로드 chart-1, 업로드 chart-2, 아래로 옅어지는 그라데이션 채움. 툴팁에 시각과 속도를 보여 준다.

## Layout
- 본문 최대폭 1320px. 그리드는 항상 `grid-cols-1`부터 시작해 넓은 화면에서 열을 나눈다(좁은 화면 넘침 방지).
- 페이지 머리: 제목 + 요약 배지 + 오른쪽 동작, 아래에 한두 줄 해석(`PageHeader description`).
