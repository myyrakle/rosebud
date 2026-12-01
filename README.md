# rosebud

MikroTik RouterOS 7 라우터를 한국어로 모니터링·설정하는 웹 화면.
RouterOS 에 익숙하지 않아도 "지금 인터넷이 괜찮은가, 어디로 나가는가"를 한눈에 보고, 자주 하는 설정을 기록·되돌리기와 함께 바꾼다.

- 개요(회선 연결도·트래픽) · 기기 · 인터넷 회선 · VPN · 포트포워딩 · 방화벽 · 로그 · 시스템 · 고급 설정(모든 메뉴) · 변경 기록
- 바이너리 하나(전부 Rust, 화면은 서버 렌더링 + htmx). 로컬 PC 에서 띄우거나 RouterOS 컨테이너로 라우터 안에서 띄운다.
- **외부 리소스 없음**: 실행 중 라우터 REST 말고는 어디에도 접속하지 않는다. 화면·아이콘은 바이너리에 들어 있고(글꼴은 OS 글꼴),
  화면 응답에 CSP(`default-src 'self'`)를 붙여 브라우저도 외부 로드를 막는다.

## 구조

전부 Rust 다. 화면은 서버가 HTML 로 그리고(askama 템플릿), 부분 갱신·버튼 동작은 htmx 로 한다. Node·npm 빌드 단계가 없다.

- `src/pages/`: 화면별 핸들러(개요 · 기기 · 인터넷 회선 · VPN · 포트포워딩 · 방화벽 · 로그 · 시스템 · 고급 설정 · 변경 기록 · 로그인).
- `templates/`: 화면 HTML(askama). 컴파일할 때 바이너리에 들어간다.
- `src/ui/`: 화면 공용 부품 — 요청 맥락(로그인 세션으로 라우터 호출), 컴포넌트, SVG 차트, 입력 창, 아이콘.
- `src/model/`: RouterOS 응답 해석(회선 상태, 규칙 문장, 로그 번역, 기기 종류, 필드 해석표).
- `src/ops.rs`: 라우터 쓰기. 모든 쓰기는 바꾸기 전 값·사용자와 함께 `$DATA_DIR/changes.jsonl` 에 남고 되돌릴 수 있다.
- `assets/`: CSS, 작은 JS(테마·모달·알림), htmx. 전부 바이너리에 들어간다(`assets/NOTICE.md`). 글꼴은 OS 글꼴을 쓴다.
- 로그인: 입력한 라우터 계정으로 `/rest/system/identity` 를 호출해 맞으면 세션 쿠키(HttpOnly, SameSite=Strict)를 준다.
  비밀번호는 서버 메모리의 세션에만 있다. 30분 무조작 또는 12시간이면 만료. 같은 IP 로그인 실패는 10분에 10번까지.
  쓰기 요청은 htmx 헤더(`HX-Request`)가 있어야 받는다.
- `docs/PRODUCT.md`, `docs/DESIGN.md`: 제품·디자인 기준. `docs/superpowers/specs/`: 설계 문서.

## 라우터 준비

RouterOS REST 는 `www`(http) 또는 `www-ssl`(https) 서비스로 열린다. 사람마다 자기 RouterOS 계정을 만들어 쓰면 변경 기록에 이름이 남는다.

```
/ip service set www address=192.168.88.0/24 disabled=no
```

## 로컬 실행

필요: Rust(stable).

```bash
cp .env.example .env     # ROUTER_URL 등
make build               # 외부 리소스 검사 → cargo build --release
./target/release/rosebud # http://127.0.0.1:8090, 라우터 계정으로 로그인
```

개발: `make dev` — 가짜 라우터(`scripts/mock/`, 계정 admin/admin)와 서버를 같이 띄운다. http://127.0.0.1:8090
가짜 라우터는 Python 3 표준 라이브러리만 쓰므로 `python3` 가 있어야 한다(실제 배포에는 필요 없다).

## RouterOS 컨테이너로 띄우기

라우터에 container 패키지가 있어야 한다. 이미지는 tar 로 올려서 라우터가 레지스트리에 접속하지 않게 한다.

```bash
make image-arm64          # rosebud-arm64.tar (RB5009 등 arm64). amd64 는 make image-amd64
```

```
# tar 를 라우터 파일로 올린 뒤
/interface veth add name=veth-rosebud address=172.17.0.2/24 gateway=172.17.0.1
/interface bridge add name=containers
/ip address add address=172.17.0.1/24 interface=containers
/interface bridge port add bridge=containers interface=veth-rosebud
/container envs add list=rosebud key=ROUTER_URL value=http://172.17.0.1
/container mounts add name=rosebud-data src=/usb1/rosebud dst=/data
/container add file=rosebud-arm64.tar interface=veth-rosebud envlist=rosebud mounts=rosebud-data root-dir=/usb1/rosebud-root start-on-boot=yes
/container start [find interface=veth-rosebud]
```

화면은 `http://172.17.0.2:8090` (LAN 에서 닿게 하려면 라우팅·방화벽을 열거나 dst-nat 한다).
컨테이너 안에서도 라우터 계정으로 로그인하므로 라우터 `www` 서비스가 `172.17.0.0/24` 에서 닿아야 한다.

## 설정 (환경변수 또는 `.env`)

| 이름 | 기본값 | 뜻 |
|---|---|---|
| `ROUTER_URL` | `http://192.168.88.1` | 라우터 REST 주소 |
| `ROUTER_CA_FILE` | 없음 | 라우터 https 인증서(또는 CA) PEM. 자체 서명 인증서를 믿을 때 |
| `ROUTER_INSECURE_TLS` | 없음 | `1` 이면 라우터 https 인증서 검증을 끈다 |
| `HOST` / `PORT` | `127.0.0.1` / `8090` | 서버 주소 (컨테이너 이미지는 `0.0.0.0`) |
| `DATA_DIR` | `./data` | 변경 기록 저장 위치 (컨테이너는 `/data`) |
| `SESSION_IDLE_MIN` / `SESSION_MAX_HOURS` | `30` / `12` | 세션 만료 |
| `COOKIE_SECURE` | 없음 | `1` 이면 쿠키에 Secure. `X-Forwarded-Proto: https` 요청에는 자동으로 붙는다 |

## 라이선스

MIT
