# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users
- 사무실 네트워크를 맡은 관리자: 문제가 생기거나 설정을 바꿀 때 노트북에서 열어 쓰고 닫는다.
- 사무실 팀 전체: 개요 화면을 사무실 모니터에 상시 띄워 두고 지나가며 인터넷·VPN 상태를 확인한다.

## Product Purpose
MikroTik 라우터(RouterOS 7) 한 대를 WebFig·WinBox 대신 이해하기 쉬운 화면으로 모니터링하고 설정한다. 성공은 "지금 인터넷이 괜찮은가"를 한눈에 알고, 기기 고정 IP·포트포워딩·VPN 피어·회선 순위 같은 자주 하는 작업을 원문 RouterOS 용어를 몰라도 끝내는 것이다.

## Positioning
RouterOS의 모든 설정 메뉴를 기능 손실 없이 한국어로 해석해 보여 주고, 모든 변경을 이전 값과 함께 기록해 되돌릴 수 있게 한다. 여러 WAN 회선의 장애 전환 상태를 실시간으로 보여 준다.

## Operating Context
- 라우터: RouterOS 7 장비 한 대. 여러 WAN 회선(물리 포트·macvlan)을 distance 순위로 장애 전환하고, 출발지별 전용 출구(mangle·routing table)를 둘 수 있다. WireGuard 인터페이스로 원격 서버·사람을 붙인다.
- 접속: rosebud 서버(로컬 PC 또는 RouterOS 컨테이너)가 라우터 REST API(/rest)를 로그인한 사용자 계정으로 대신 호출한다. 서버는 라우터 말고 어디에도 접속하지 않는다.

## Capabilities and Constraints
- 화면: 개요, 기기, 인터넷 회선, VPN, 포트포워딩, 방화벽, 로그, 시스템, 고급 설정(모든 메뉴 직접 편집), 변경 기록(되돌리기).
- 운영 장비: 연결을 끊을 수 있는 조작은 확인을 거친다. 기능을 줄이거나 숨기지 않는다.
- UI 언어는 한국어. 전문 용어 필드·메뉴에는 한 줄짜리 짧은 해석을 단다.
- 스택: 화면은 React + Vite + shadcn/ui(Base UI) + Tailwind 4 + TanStack Query + Recharts, 서버는 Rust(axum). 빌드한 화면을 서버 바이너리에 넣어 파일 하나로 배포한다.
- 외부 리소스 없음: 실행 중 CDN·외부 폰트·통계·업데이트 확인 등 라우터 밖으로 나가는 요청을 하지 않는다. 폰트·아이콘은 모두 바이너리에 들어 있다.

## Brand Commitments
- 브랜드 자산 없음. 화면 이름은 라우터 identity를 쓴다.
- 피할 것: 흔한 SaaS 관리자 화면(회색 카드와 표의 반복), 네온 해커·게이밍 느낌, 장난스럽거나 귀여운 느낌, 정보 밀도가 줄어드는 것.

## Evidence on Hand
- 실시간 라우터 데이터(REST)가 전부다. 별도 이미지·로고·문서 없음.

## Product Principles
1. 상태가 먼저다. 인터넷·회선·VPN이 정상인지가 어느 화면에서든 가장 먼저 읽힌다.
2. 원문을 숨기지 않고 해석한다. 한국어 해석 옆에 RouterOS 원래 이름을 남긴다.
3. 되돌릴 수 있어야 바꿀 수 있다. 모든 변경은 기록되고 되돌릴 수 있다.
4. 밀도를 지킨다. 보기 좋게 하느라 숫자와 상태를 줄이지 않는다.
