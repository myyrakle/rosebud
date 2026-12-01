//! RouterOS 필드 해석표(고급 설정 화면용). 필드 종류·선택지·묶음(섹션)·한국어 설명·메뉴 목록·표시 값·기간 표시.
//! 이 표가 rosebud 의 핵심 지식이다. 값 표(FIELDS 등)는 원본 web/src/lib/schema.ts 와 한 항목도 빠짐없이 같아야 한다.

use std::{borrow::Cow, cmp::Ordering, collections::HashMap, sync::LazyLock};

use regex_lite::Regex;

/// 입력 방식.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Bool,
    Enum,
    Flags,
    Iface,
    IfaceList,
    AddrList,
    Secret,
    Longtext,
}

/// (값, 이름, 설명). 설명이 없으면 "".
pub type Opt = (&'static str, &'static str, &'static str);

/// 편집 화면의 묶음.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section {
    Basic,
    Match,
    Action,
    Advanced,
    Status,
}

/// 화면에 그리는 순서.
pub const SECTION_ORDER: [Section; 5] = [Section::Basic, Section::Match, Section::Action, Section::Advanced, Section::Status];

impl Section {
    pub fn title(self) -> &'static str {
        match self {
            Section::Basic => "기본",
            Section::Match => "조건",
            Section::Action => "동작",
            Section::Advanced => "세부 설정",
            Section::Status => "현재 상태",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Section::Basic => "basic",
            Section::Match => "match",
            Section::Action => "action",
            Section::Advanced => "advanced",
            Section::Status => "status",
        }
    }
}

/// 필드 하나의 해석.
#[derive(Clone, Copy, Debug)]
pub struct FieldDef {
    pub label: &'static str,
    /// 없으면 값 모양(true/false, yes/no)으로 스위치인지 정한다.
    pub kind: Option<Kind>,
    pub options: &'static [Opt],
    pub section: Section,
    pub readonly: bool,
    pub hint: &'static str,
}

/// 메뉴(RouterOS 경로) 하나.
#[derive(Clone, Copy, Debug)]
pub struct MenuDef {
    pub group: &'static str,
    pub path: &'static str,
    pub title: &'static str,
    /// 목록 표의 열. 비어 있으면 단일 설정이거나 값에서 고른다.
    pub columns: &'static [&'static str],
    /// 추가할 때 처음 보여 줄 필드.
    pub add_fields: Option<&'static [&'static str]>,
    pub readonly: bool,
    pub limit: Option<usize>,
    pub hint: &'static str,
}

pub const ACTION_OPTIONS: &[Opt] = &[
    ("accept", "허용", "조건에 맞으면 통과시키고 검사를 끝냄"),
    ("drop", "차단 (응답 없음)", "조용히 버림. 상대는 시간 초과로 알게 됨"),
    ("reject", "거부 (응답 보냄)", "버리고 거부했다고 바로 알려 줌"),
    (
        "fasttrack-connection",
        "빠른 경로",
        "이미 허용된 연결을 방화벽 검사 없이 빠르게 처리",
    ),
    ("dst-nat", "포트포워딩 (목적지 변환)", "들어온 접속을 내부 기기 주소·포트로 넘김"),
    ("src-nat", "출발지 주소 변환", "나가는 패킷의 출발지를 지정한 주소로 바꿈"),
    (
        "masquerade",
        "공인 IP로 바꿔 내보내기",
        "내부 기기가 인터넷을 쓸 수 있게 하는 공유 설정",
    ),
    ("redirect", "라우터로 돌리기", "목적지를 라우터 자신으로 바꿈 (프록시·DNS 강제 등)"),
    ("netmap", "대역 1:1 변환", "주소 대역 전체를 다른 대역으로 1:1 대응"),
    ("mark-connection", "연결에 표시", "연결에 이름표를 붙여 뒤 규칙의 조건으로 씀"),
    ("mark-routing", "경로 표시", "이 이름의 경로표로 보내게 함 (회선 지정)"),
    ("mark-packet", "패킷 표시", "패킷에 이름표를 붙임 (속도 제한 등에 씀)"),
    ("change-mss", "MSS 바꾸기", "TCP 최대 조각 크기를 조정"),
    (
        "add-src-to-address-list",
        "출발지를 목록에 추가",
        "보낸 쪽 IP를 주소 목록에 넣음 (차단 목록 만들기)",
    ),
    ("add-dst-to-address-list", "목적지를 목록에 추가", "받는 쪽 IP를 주소 목록에 넣음"),
    ("jump", "다른 체인으로 이동", "사용자 체인으로 가서 그쪽 규칙을 검사"),
    ("return", "원래 체인으로 복귀", "점프해 온 체인으로 돌아감"),
    ("passthrough", "통과 (집계만)", "아무것도 안 하고 횟수만 셈"),
    ("log", "기록만", "로그만 남기고 다음 규칙으로"),
    ("tarpit", "붙잡아 두기", "공격 연결을 붙잡아 상대 자원을 소모시킴"),
    ("notrack", "연결 추적 안 함", "연결 추적 없이 처리 (Raw 전용)"),
];
pub const CHAIN_OPTIONS: &[Opt] = &[
    (
        "input",
        "라우터로 들어오는 접속",
        "라우터 자신이 받는 접속 (관리 화면, VPN, DNS 등)",
    ),
    (
        "forward",
        "라우터를 거쳐 가는 접속",
        "내부 기기 ↔ 인터넷처럼 라우터를 지나가는 접속",
    ),
    ("output", "라우터가 내보내는 접속", "라우터 자신이 밖으로 보내는 접속"),
    ("srcnat", "나가는 주소 변환", "밖으로 나갈 때 출발지 주소를 바꾸는 단계"),
    ("dstnat", "들어오는 주소 변환", "들어올 때 목적지 주소를 바꾸는 단계 (포트포워딩)"),
    ("prerouting", "들어온 직후", "경로를 정하기 전, 가장 먼저 보는 단계"),
    ("postrouting", "나가기 직전", "경로가 정해진 뒤 마지막으로 보는 단계"),
];
pub const PROTOCOL_OPTIONS: &[Opt] = &[
    ("", "모든 프로토콜", "종류를 가리지 않음"),
    ("tcp", "TCP", "웹·SSH·대부분의 서비스"),
    ("udp", "UDP", "DNS·VPN·게임·영상통화"),
    ("icmp", "ICMP", "ping 같은 진단 신호"),
    ("gre", "GRE", "일부 VPN 터널"),
    ("ipsec-esp", "IPsec ESP", "IPsec VPN 암호화 패킷"),
    ("ospf", "OSPF", "라우터끼리 경로 교환"),
];
pub const CONN_STATE_OPTIONS: &[Opt] = &[
    ("new", "새 연결", "처음 맺으려는 연결"),
    ("established", "맺은 연결", "이미 양쪽이 주고받는 연결"),
    ("related", "관련 연결", "기존 연결에서 파생된 연결 (FTP 데이터 등)"),
    ("untracked", "추적 안 함", "Raw에서 추적을 끈 연결"),
    ("invalid", "잘못된 패킷", "어느 연결에도 속하지 않는 비정상 패킷"),
];

/// 필드 정의. 순서가 화면 정렬 순서(fieldRank)다.
pub const FIELDS: &[(&str, FieldDef)] = &[
    (
        "name",
        FieldDef {
            label: "이름",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "comment",
        FieldDef {
            label: "메모",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "disabled",
        FieldDef {
            label: "사용",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "list",
        FieldDef {
            label: "목록 이름",
            kind: Some(Kind::AddrList),
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "address",
        FieldDef {
            label: "주소",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "interface",
        FieldDef {
            label: "인터페이스",
            kind: Some(Kind::Iface),
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "mac-address",
        FieldDef {
            label: "MAC 주소",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "group",
        FieldDef {
            label: "권한 그룹",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "password",
        FieldDef {
            label: "비밀번호",
            kind: Some(Kind::Secret),
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "server",
        FieldDef {
            label: "DHCP 서버",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "bridge",
        FieldDef {
            label: "브리지",
            kind: Some(Kind::Iface),
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "listen-port",
        FieldDef {
            label: "수신 포트",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "public-key",
        FieldDef {
            label: "공개키",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "private-key",
        FieldDef {
            label: "개인키",
            kind: Some(Kind::Secret),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "preshared-key",
        FieldDef {
            label: "사전 공유키",
            kind: Some(Kind::Secret),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "allowed-address",
        FieldDef {
            label: "허용 주소",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "endpoint-address",
        FieldDef {
            label: "상대 주소",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "endpoint-port",
        FieldDef {
            label: "상대 포트",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "persistent-keepalive",
        FieldDef {
            label: "연결 유지 주기",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "client-allowed-address",
        FieldDef {
            label: "클라이언트 허용 주소",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "client-endpoint",
        FieldDef {
            label: "클라이언트 접속 주소",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "client-dns",
        FieldDef {
            label: "클라이언트 DNS",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "client-listen-port",
        FieldDef {
            label: "클라이언트 포트",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "client-keepalive",
        FieldDef {
            label: "클라이언트 연결 유지",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "port",
        FieldDef {
            label: "포트",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "proto",
        FieldDef {
            label: "프로토콜",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "max-sessions",
        FieldDef {
            label: "최대 동시 접속",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "certificate",
        FieldDef {
            label: "인증서",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "tls-version",
        FieldDef {
            label: "TLS 버전",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "vrf",
        FieldDef {
            label: "VRF",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "mtu",
        FieldDef {
            label: "MTU",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "arp",
        FieldDef {
            label: "ARP",
            kind: Some(Kind::Enum),
            options: &[
                ("enabled", "사용", "보통 이 값"),
                ("disabled", "사용 안 함", "정적 ARP만 통신 가능"),
                ("proxy-arp", "프록시 ARP", "다른 망 주소도 대신 응답"),
                ("reply-only", "응답만", "ARP 표에 있는 기기만 통신 가능 (보안용)"),
                ("local-proxy-arp", "로컬 프록시 ARP", "같은 포트 기기끼리도 라우터를 거치게 함"),
            ],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "arp-timeout",
        FieldDef {
            label: "ARP 유지 시간",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "loop-protect",
        FieldDef {
            label: "루프 방지",
            kind: Some(Kind::Enum),
            options: &[
                ("default", "기본값", "인터페이스 종류에 맞게 자동"),
                ("on", "켜기", "케이블 고리를 감지하면 포트를 잠시 끔"),
                ("off", "끄기", ""),
            ],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "loop-protect-disable-time",
        FieldDef {
            label: "루프 감지 시 차단 시간",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "loop-protect-send-interval",
        FieldDef {
            label: "루프 감지 주기",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "dst-address",
        FieldDef {
            label: "목적지 주소",
            kind: None,
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "src-address",
        FieldDef {
            label: "출발지 주소",
            kind: None,
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "gateway",
        FieldDef {
            label: "게이트웨이",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "distance",
        FieldDef {
            label: "우선순위 (작을수록 먼저)",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "routing-table",
        FieldDef {
            label: "라우팅 테이블",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "check-gateway",
        FieldDef {
            label: "게이트웨이 감시",
            kind: Some(Kind::Enum),
            options: &[
                ("", "안 함", "게이트웨이가 죽어도 경로를 유지"),
                ("ping", "ping으로 확인", "10초마다 ping, 응답 없으면 경로를 뺌 (장애 전환용)"),
                ("arp", "ARP로 확인", "같은 망 게이트웨이에 ARP로 확인"),
                ("bfd", "BFD로 확인", "BFD 프로토콜로 빠르게 감지"),
            ],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "scope",
        FieldDef {
            label: "범위 (scope)",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "target-scope",
        FieldDef {
            label: "대상 범위 (target-scope)",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "pref-src",
        FieldDef {
            label: "우선 출발지 주소",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "network",
        FieldDef {
            label: "네트워크",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "fib",
        FieldDef {
            label: "실제 경로표에 반영",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "table",
        FieldDef {
            label: "라우팅 테이블",
            kind: None,
            options: &[],
            section: Section::Action,
            readonly: false,
            hint: "",
        },
    ),
    (
        "address-pool",
        FieldDef {
            label: "주소 풀",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "lease-time",
        FieldDef {
            label: "임대 기간",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "lease-script",
        FieldDef {
            label: "임대 시 실행 스크립트",
            kind: Some(Kind::Longtext),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "address-lists",
        FieldDef {
            label: "등록할 주소 목록",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "dynamic-lease-identifiers",
        FieldDef {
            label: "기기 식별 기준",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "use-radius",
        FieldDef {
            label: "RADIUS 사용",
            kind: Some(Kind::Enum),
            options: &[
                ("no", "안 함", "보통 이 값"),
                ("yes", "사용", "RADIUS 서버에 물어보고 IP를 줌"),
                ("accounting", "과금만", "사용량 기록만 RADIUS로 보냄"),
            ],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "use-reconfigure",
        FieldDef {
            label: "재설정 메시지 사용",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "support-broadband-tr101",
        FieldDef {
            label: "TR-101 지원",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "client-id",
        FieldDef {
            label: "클라이언트 ID",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "dhcp-option",
        FieldDef {
            label: "DHCP 옵션",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "dns-server",
        FieldDef {
            label: "DNS 서버",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "ntp-server",
        FieldDef {
            label: "NTP 서버",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "wins-server",
        FieldDef {
            label: "WINS 서버",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "caps-manager",
        FieldDef {
            label: "CAPsMAN 주소",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "netmask",
        FieldDef {
            label: "서브넷 마스크",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "domain",
        FieldDef {
            label: "도메인",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "ranges",
        FieldDef {
            label: "주소 범위",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "next-pool",
        FieldDef {
            label: "다 쓰면 넘어갈 풀",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "add-default-route",
        FieldDef {
            label: "기본 경로 자동 추가",
            kind: Some(Kind::Enum),
            options: &[
                ("yes", "추가", "받은 게이트웨이를 인터넷 기본 경로로 등록"),
                ("no", "안 함", "경로는 직접 관리 (다중 회선이면 보통 이 값)"),
                ("special-classless", "특수 클래스리스", "통신사가 보낸 경로 옵션까지 반영"),
            ],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "default-route-distance",
        FieldDef {
            label: "기본 경로 우선순위",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "default-route-tables",
        FieldDef {
            label: "기본 경로 테이블",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "use-peer-dns",
        FieldDef {
            label: "통신사 DNS 사용",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "use-peer-ntp",
        FieldDef {
            label: "통신사 시간 서버 사용",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "dhcp-options",
        FieldDef {
            label: "보낼 DHCP 옵션",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "allow-reconfigure",
        FieldDef {
            label: "재설정 허용",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "use-broadcast",
        FieldDef {
            label: "브로드캐스트 사용",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "servers",
        FieldDef {
            label: "DNS 서버",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "allow-remote-requests",
        FieldDef {
            label: "내부 기기 DNS 질의에 응답",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "cache-size",
        FieldDef {
            label: "캐시 크기 (KiB)",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "cache-max-ttl",
        FieldDef {
            label: "캐시 최대 보관",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "use-doh-server",
        FieldDef {
            label: "DNS over HTTPS 서버",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "verify-doh-cert",
        FieldDef {
            label: "DoH 인증서 검증",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "doh-max-concurrent-queries",
        FieldDef {
            label: "DoH 최대 동시 질의",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "doh-max-server-connections",
        FieldDef {
            label: "DoH 최대 연결",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "doh-timeout",
        FieldDef {
            label: "DoH 제한 시간",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "max-concurrent-queries",
        FieldDef {
            label: "최대 동시 질의",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "max-concurrent-tcp-sessions",
        FieldDef {
            label: "최대 TCP 세션",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "max-udp-packet-size",
        FieldDef {
            label: "최대 UDP 패킷 크기",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "query-server-timeout",
        FieldDef {
            label: "서버당 질의 제한 시간",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "query-total-timeout",
        FieldDef {
            label: "전체 질의 제한 시간",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "address-list-extra-time",
        FieldDef {
            label: "주소 목록 추가 유지 시간",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "mdns-repeat-ifaces",
        FieldDef {
            label: "mDNS 중계 인터페이스",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "ttl",
        FieldDef {
            label: "유지 시간 (TTL)",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "regexp",
        FieldDef {
            label: "이름 패턴 (정규식)",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "match-subdomain",
        FieldDef {
            label: "하위 도메인 포함",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "cname",
        FieldDef {
            label: "CNAME 대상",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "forward-to",
        FieldDef {
            label: "전달할 DNS 서버",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "chain",
        FieldDef {
            label: "적용 위치",
            kind: Some(Kind::Enum),
            options: CHAIN_OPTIONS,
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "protocol",
        FieldDef {
            label: "프로토콜",
            kind: Some(Kind::Enum),
            options: PROTOCOL_OPTIONS,
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "frame-types",
        FieldDef {
            label: "허용 프레임",
            kind: Some(Kind::Enum),
            options: &[
                ("admit-all", "모두 허용", "태그 있는/없는 프레임 모두"),
                (
                    "admit-only-untagged-and-priority-tagged",
                    "태그 없는 것만",
                    "일반 기기가 꽂히는 포트",
                ),
                ("admit-only-vlan-tagged", "VLAN 태그 있는 것만", "스위치끼리 잇는 트렁크 포트"),
            ],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "edge",
        FieldDef {
            label: "종단 포트",
            kind: Some(Kind::Enum),
            options: &[
                ("auto", "자동", "보통 이 값"),
                ("yes", "예", "PC 등 끝 기기만 연결 (즉시 통신)"),
                ("no", "아니오", "다른 스위치가 연결될 수 있음"),
                ("no-discover", "아니오 (감지 안 함)", ""),
                ("yes-discover", "예 (감지)", ""),
            ],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "mode",
        FieldDef {
            label: "모드",
            kind: Some(Kind::Enum),
            options: &[
                ("bridge", "브리지", "같은 실제 포트의 가상 포트끼리 통신 가능"),
                ("private", "격리", "가상 포트끼리 통신 불가"),
            ],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "type",
        FieldDef {
            label: "종류",
            kind: Some(Kind::Enum),
            options: &[
                ("A", "A (IPv4 주소)", "이름 → IPv4"),
                ("AAAA", "AAAA (IPv6 주소)", ""),
                ("CNAME", "CNAME (별칭)", "다른 이름으로 연결"),
                ("FWD", "전달", "특정 DNS 서버로 넘김"),
                ("MX", "MX (메일)", ""),
                ("TXT", "TXT (텍스트)", ""),
            ],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "dst-port",
        FieldDef {
            label: "목적지 포트",
            kind: None,
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "src-port",
        FieldDef {
            label: "출발지 포트",
            kind: None,
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "port_",
        FieldDef {
            label: "포트",
            kind: None,
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "in-interface",
        FieldDef {
            label: "들어온 인터페이스",
            kind: Some(Kind::Iface),
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "out-interface",
        FieldDef {
            label: "나가는 인터페이스",
            kind: Some(Kind::Iface),
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "in-interface-list",
        FieldDef {
            label: "들어온 인터페이스 묶음",
            kind: Some(Kind::IfaceList),
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "out-interface-list",
        FieldDef {
            label: "나가는 인터페이스 묶음",
            kind: Some(Kind::IfaceList),
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "src-address-list",
        FieldDef {
            label: "출발지 주소 목록",
            kind: Some(Kind::AddrList),
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "dst-address-list",
        FieldDef {
            label: "목적지 주소 목록",
            kind: Some(Kind::AddrList),
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "src-address-type",
        FieldDef {
            label: "출발지 주소 유형",
            kind: None,
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "dst-address-type",
        FieldDef {
            label: "목적지 주소 유형",
            kind: Some(Kind::Enum),
            options: &[
                ("", "상관없음", ""),
                ("local", "라우터 자신", "라우터의 어떤 IP로 오든 해당 (공인 IP가 바뀌어도 동작)"),
                ("unicast", "유니캐스트", "한 기기에게 가는 일반 패킷"),
                ("broadcast", "브로드캐스트", "망 전체에 뿌리는 패킷"),
                ("multicast", "멀티캐스트", "여러 기기 그룹에게 가는 패킷"),
            ],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "connection-state",
        FieldDef {
            label: "연결 상태",
            kind: Some(Kind::Flags),
            options: CONN_STATE_OPTIONS,
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "connection-nat-state",
        FieldDef {
            label: "주소 변환 상태",
            kind: Some(Kind::Enum),
            options: &[
                ("", "상관없음", ""),
                ("dstnat", "포트포워딩된 연결", "들어오면서 목적지가 바뀐 연결"),
                ("!dstnat", "포트포워딩 안 된 연결", "WAN에서 들어온 원치 않는 접속을 막을 때 씀"),
                ("srcnat", "출발지 변환된 연결", ""),
                ("!srcnat", "출발지 변환 안 된 연결", ""),
            ],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "connection-mark",
        FieldDef {
            label: "연결 표시",
            kind: None,
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "routing-mark",
        FieldDef {
            label: "경로 표시",
            kind: None,
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "packet-mark",
        FieldDef {
            label: "패킷 표시",
            kind: None,
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "ipsec-policy",
        FieldDef {
            label: "IPsec 정책",
            kind: Some(Kind::Enum),
            options: &[
                ("", "상관없음", ""),
                ("in,ipsec", "IPsec으로 들어온 것", "IPsec 터널을 통해 들어온 패킷"),
                ("out,ipsec", "IPsec으로 나갈 것", "IPsec 터널로 나갈 패킷"),
                ("in,none", "IPsec 아닌 수신", ""),
                ("out,none", "IPsec 아닌 송신", "IPsec 터널로 나가지 않는 패킷 (NAT 예외에 씀)"),
            ],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "icmp-options",
        FieldDef {
            label: "ICMP 종류",
            kind: None,
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "tcp-flags",
        FieldDef {
            label: "TCP 플래그",
            kind: None,
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "connection-limit",
        FieldDef {
            label: "연결 수 제한",
            kind: None,
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "limit",
        FieldDef {
            label: "속도 제한",
            kind: None,
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "dst-limit",
        FieldDef {
            label: "목적지별 속도 제한",
            kind: None,
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "layer7_protocol",
        FieldDef {
            label: "L7 프로토콜",
            kind: None,
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "layer7-protocol",
        FieldDef {
            label: "L7 프로토콜",
            kind: None,
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "content",
        FieldDef {
            label: "내용 포함",
            kind: None,
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "time",
        FieldDef {
            label: "적용 시간대",
            kind: None,
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "hotspot",
        FieldDef {
            label: "핫스팟",
            kind: None,
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "nth",
        FieldDef {
            label: "N번째마다",
            kind: None,
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "per-connection-classifier",
        FieldDef {
            label: "연결별 분배",
            kind: None,
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "src-mac-address",
        FieldDef {
            label: "출발지 MAC",
            kind: None,
            options: &[],
            section: Section::Match,
            readonly: false,
            hint: "",
        },
    ),
    (
        "action",
        FieldDef {
            label: "동작",
            kind: Some(Kind::Enum),
            options: ACTION_OPTIONS,
            section: Section::Action,
            readonly: false,
            hint: "",
        },
    ),
    (
        "to-addresses",
        FieldDef {
            label: "바꿀 주소",
            kind: None,
            options: &[],
            section: Section::Action,
            readonly: false,
            hint: "",
        },
    ),
    (
        "to-ports",
        FieldDef {
            label: "바꿀 포트",
            kind: None,
            options: &[],
            section: Section::Action,
            readonly: false,
            hint: "",
        },
    ),
    (
        "new-connection-mark",
        FieldDef {
            label: "붙일 연결 표시",
            kind: None,
            options: &[],
            section: Section::Action,
            readonly: false,
            hint: "",
        },
    ),
    (
        "new-routing-mark",
        FieldDef {
            label: "붙일 경로 표시",
            kind: None,
            options: &[],
            section: Section::Action,
            readonly: false,
            hint: "",
        },
    ),
    (
        "new-packet-mark",
        FieldDef {
            label: "붙일 패킷 표시",
            kind: None,
            options: &[],
            section: Section::Action,
            readonly: false,
            hint: "",
        },
    ),
    (
        "passthrough",
        FieldDef {
            label: "다음 규칙도 계속 검사",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Action,
            readonly: false,
            hint: "",
        },
    ),
    (
        "jump-target",
        FieldDef {
            label: "이동할 체인",
            kind: None,
            options: &[],
            section: Section::Action,
            readonly: false,
            hint: "",
        },
    ),
    (
        "address-list",
        FieldDef {
            label: "추가할 주소 목록",
            kind: Some(Kind::AddrList),
            options: &[],
            section: Section::Action,
            readonly: false,
            hint: "",
        },
    ),
    (
        "address-list-timeout",
        FieldDef {
            label: "목록 유지 시간",
            kind: None,
            options: &[],
            section: Section::Action,
            readonly: false,
            hint: "",
        },
    ),
    (
        "log",
        FieldDef {
            label: "로그 남기기",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Action,
            readonly: false,
            hint: "",
        },
    ),
    (
        "log-prefix",
        FieldDef {
            label: "로그 머리말",
            kind: None,
            options: &[],
            section: Section::Action,
            readonly: false,
            hint: "",
        },
    ),
    (
        "reject-with",
        FieldDef {
            label: "거부 응답 종류",
            kind: None,
            options: &[],
            section: Section::Action,
            readonly: false,
            hint: "",
        },
    ),
    (
        "timeout",
        FieldDef {
            label: "유지 시간",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "protocol-mode",
        FieldDef {
            label: "루프 방지 방식",
            kind: Some(Kind::Enum),
            options: &[
                ("none", "안 함", "케이블 고리가 생기면 망이 마비될 수 있음"),
                ("stp", "STP", "오래된 방식, 전환이 느림"),
                ("rstp", "RSTP", "보통 이 값. 빠르게 고리를 차단"),
                ("mstp", "MSTP", "VLAN별로 따로 계산"),
            ],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "vlan-filtering",
        FieldDef {
            label: "VLAN 필터링",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "igmp-snooping",
        FieldDef {
            label: "IGMP 스누핑",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "dhcp-snooping",
        FieldDef {
            label: "DHCP 스누핑",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "fast-forward",
        FieldDef {
            label: "빠른 전달",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "auto-mac",
        FieldDef {
            label: "MAC 자동 선택",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "admin-mac",
        FieldDef {
            label: "고정 MAC",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "ageing-time",
        FieldDef {
            label: "MAC 기억 시간",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "priority",
        FieldDef {
            label: "우선순위",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "pvid",
        FieldDef {
            label: "기본 VLAN ID",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "ingress-filtering",
        FieldDef {
            label: "수신 필터링",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "horizon",
        FieldDef {
            label: "수평 분할",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "hw",
        FieldDef {
            label: "하드웨어 가속",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "vlan-id",
        FieldDef {
            label: "VLAN ID",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "bpdu-guard",
        FieldDef {
            label: "BPDU 보호",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "trusted",
        FieldDef {
            label: "신뢰 포트 (DHCP)",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "include",
        FieldDef {
            label: "포함할 묶음",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "exclude",
        FieldDef {
            label: "제외할 묶음",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "auto-negotiation",
        FieldDef {
            label: "속도 자동 협상",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "speed",
        FieldDef {
            label: "속도",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "full-duplex",
        FieldDef {
            label: "전이중",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "advertise",
        FieldDef {
            label: "알릴 속도",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "tx-flow-control",
        FieldDef {
            label: "송신 흐름 제어",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "rx-flow-control",
        FieldDef {
            label: "수신 흐름 제어",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "bandwidth",
        FieldDef {
            label: "대역폭 제한",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "time-zone-name",
        FieldDef {
            label: "시간대",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "time-zone-autodetect",
        FieldDef {
            label: "시간대 자동 감지",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "date",
        FieldDef {
            label: "날짜",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "enabled",
        FieldDef {
            label: "사용",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "start-time",
        FieldDef {
            label: "시작 시각",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "start-date",
        FieldDef {
            label: "시작 날짜",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "interval",
        FieldDef {
            label: "반복 주기",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "on-event",
        FieldDef {
            label: "실행할 내용",
            kind: Some(Kind::Longtext),
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "source",
        FieldDef {
            label: "스크립트 내용",
            kind: Some(Kind::Longtext),
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "policy",
        FieldDef {
            label: "권한",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "dont-require-permissions",
        FieldDef {
            label: "권한 검사 생략",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "skin",
        FieldDef {
            label: "화면 구성",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "inactivity-timeout",
        FieldDef {
            label: "자동 로그아웃 시간",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "inactivity-policy",
        FieldDef {
            label: "자동 로그아웃 방식",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "ddns-enabled",
        FieldDef {
            label: "DDNS 사용",
            kind: Some(Kind::Enum),
            options: &[
                ("auto", "자동", "Back To Home 등 필요할 때만 켬"),
                ("yes", "사용", "고정 도메인으로 공인 IP를 계속 갱신"),
                ("no", "안 함", ""),
            ],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "ddns-update-interval",
        FieldDef {
            label: "DDNS 갱신 주기",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "update-time",
        FieldDef {
            label: "시간 동기화",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "back-to-home-vpn",
        FieldDef {
            label: "Back To Home VPN",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "allow-disable-external-interface",
        FieldDef {
            label: "외부 인터페이스 끄기 허용",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "show-dummy-rule",
        FieldDef {
            label: "더미 규칙 표시",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "host",
        FieldDef {
            label: "감시 대상 주소",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "up-script",
        FieldDef {
            label: "살아났을 때 실행",
            kind: Some(Kind::Longtext),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "down-script",
        FieldDef {
            label: "죽었을 때 실행",
            kind: Some(Kind::Longtext),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "target",
        FieldDef {
            label: "대상",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "max-limit",
        FieldDef {
            label: "최대 속도 (업/다운)",
            kind: None,
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "limit-at",
        FieldDef {
            label: "보장 속도 (업/다운)",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "burst-limit",
        FieldDef {
            label: "순간 최대 속도",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "queue",
        FieldDef {
            label: "큐 종류",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "parent",
        FieldDef {
            label: "상위 큐",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "ip-forward",
        FieldDef {
            label: "IP 전달",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "rp-filter",
        FieldDef {
            label: "역경로 필터",
            kind: Some(Kind::Enum),
            options: &[
                ("no", "안 함", "다중 회선·장애 전환이면 보통 이 값"),
                ("strict", "엄격", "들어온 포트로 돌아갈 수 없는 패킷은 버림 (다중 회선에서 문제)"),
                ("loose", "느슨", "어느 경로로든 돌아갈 수 있으면 통과"),
            ],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "tcp-syncookies",
        FieldDef {
            label: "SYN 쿠키 (SYN 폭주 방어)",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
    (
        "allow-fast-path",
        FieldDef {
            label: "빠른 경로 허용",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "accept-redirects",
        FieldDef {
            label: "리다이렉트 수락",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "accept-source-route",
        FieldDef {
            label: "소스 라우팅 수락",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "send-redirects",
        FieldDef {
            label: "리다이렉트 보내기",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "secure-redirects",
        FieldDef {
            label: "안전한 리다이렉트만",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "icmp-rate-limit",
        FieldDef {
            label: "ICMP 속도 제한",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "icmp-rate-mask",
        FieldDef {
            label: "ICMP 제한 대상",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "icmp-errors-use-inbound-interface-address",
        FieldDef {
            label: "ICMP 오류에 수신 주소 사용",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "max-neighbor-entries",
        FieldDef {
            label: "최대 이웃 항목",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "ipv4-multipath-hash-policy",
        FieldDef {
            label: "다중 경로 분배 기준",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "tcp-timestamps",
        FieldDef {
            label: "TCP 타임스탬프",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "sfp-shutdown-temperature",
        FieldDef {
            label: "SFP 과열 차단 온도",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "sfp-rate-select",
        FieldDef {
            label: "SFP 속도 선택",
            kind: None,
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "sfp-ignore-rx-los",
        FieldDef {
            label: "SFP 신호 없음 무시",
            kind: Some(Kind::Bool),
            options: &[],
            section: Section::Advanced,
            readonly: false,
            hint: "",
        },
    ),
    (
        "contents",
        FieldDef {
            label: "내용",
            kind: Some(Kind::Longtext),
            options: &[],
            section: Section::Basic,
            readonly: false,
            hint: "",
        },
    ),
];

/// 상태(읽기 전용) 필드 이름.
pub const STATUS_LABELS: &[(&str, &str)] = &[
    (".id", "내부 ID"),
    (".nextid", "다음 항목 ID"),
    ("dynamic", "자동 생성"),
    ("invalid", "오류 상태"),
    ("bytes", "처리한 데이터"),
    ("packets", "처리한 패킷"),
    ("running", "동작 중"),
    ("active", "사용 중"),
    ("inactive", "비활성"),
    ("static", "고정"),
    ("immediate-gw", "실제 게이트웨이"),
    ("actual-interface", "실제 인터페이스"),
    ("status", "상태"),
    ("last-seen", "마지막 응답"),
    ("expires-after", "임대 남은 시간"),
    ("active-address", "현재 IP"),
    ("active-mac-address", "현재 MAC"),
    ("active-client-id", "현재 클라이언트 ID"),
    ("active-server", "응답한 서버"),
    ("host-name", "기기가 알린 이름"),
    ("class-id", "기기 종류 ID"),
    ("blocked", "차단됨"),
    ("radius", "RADIUS"),
    ("age", "임대 경과"),
    ("rx", "받은 데이터"),
    ("tx", "보낸 데이터"),
    ("last-handshake", "마지막 연결"),
    ("current-endpoint-address", "현재 접속 주소"),
    ("current-endpoint-port", "현재 접속 포트"),
    ("debug-info", "디버그 정보"),
    ("slave", "하위 포트"),
    ("actual-mtu", "실제 MTU"),
    ("creation-time", "만든 시각"),
    ("rx-byte", "받은 바이트"),
    ("tx-byte", "보낸 바이트"),
    ("rx-packet", "받은 패킷"),
    ("tx-packet", "보낸 패킷"),
    ("rx-drop", "받다 버린 패킷"),
    ("tx-drop", "보내다 버린 패킷"),
    ("tx-queue-drop", "대기열 초과로 버림"),
    ("rx-error", "수신 오류"),
    ("tx-error", "송신 오류"),
    ("link-downs", "링크 끊긴 횟수"),
    ("last-link-up-time", "마지막 연결 시각"),
    ("last-link-down-time", "마지막 끊김 시각"),
    ("default-name", "기본 이름"),
    ("max-l2mtu", "최대 L2 MTU"),
    ("l2mtu", "L2 MTU"),
    ("fp-rx-byte", "빠른 경로 수신"),
    ("fp-tx-byte", "빠른 경로 송신"),
    ("fp-rx-packet", "빠른 경로 수신 패킷"),
    ("fp-tx-packet", "빠른 경로 송신 패킷"),
    ("fp-rps-drop", "빠른 경로 버림"),
    ("dynamic-servers", "통신사가 준 DNS"),
    ("cache-used", "사용 중인 캐시"),
    ("public-address", "공인 주소"),
    ("available", "남은 주소"),
    ("used", "사용 중"),
    ("total", "전체"),
    ("dhcp-server", "응답한 DHCP 서버"),
    ("primary-dns", "받은 DNS 1"),
    ("secondary-dns", "받은 DNS 2"),
    ("builtin", "기본 제공"),
    ("complete", "응답 확인"),
    ("dhcp", "DHCP로 등록"),
    ("published", "대리 응답"),
    ("last-logged-in", "마지막 로그인"),
    ("expired", "만료"),
    ("size", "크기"),
    ("last-modified", "수정 시각"),
    ("version", "버전"),
    ("build-time", "빌드 시각"),
    ("scheduled", "예약된 작업"),
    ("freq-drift", "시계 오차"),
    ("time", "시각"),
    ("gmt-offset", "UTC 차이"),
    ("dst-active", "서머타임"),
    ("loop-protect-status", "루프 감지 상태"),
    ("orig-mac-address", "원래 MAC"),
    ("ecmp", "다중 경로"),
    ("connect", "직접 연결"),
    ("local-address", "로컬 주소"),
    ("discovered-by", "발견 방식"),
    ("identity", "장비 이름"),
    ("platform", "플랫폼"),
    ("system-caps", "장비 기능"),
    ("system-caps-enabled", "켜진 기능"),
    ("unpack", "압축 방식"),
    ("ipv4-fast-path-active", "빠른 경로 동작"),
    ("ipv4-fasttrack-active", "FastTrack 동작"),
    ("ipv4-fast-path-bytes", "빠른 경로 바이트"),
    ("ipv4-fast-path-packets", "빠른 경로 패킷"),
    ("ipv4-fasttrack-bytes", "FastTrack 바이트"),
    ("ipv4-fasttrack-packets", "FastTrack 패킷"),
    ("orig-bytes", "보낸 바이트"),
    ("repl-bytes", "받은 바이트"),
    ("orig-rate", "보내는 속도"),
    ("repl-rate", "받는 속도"),
    ("tcp-state", "TCP 상태"),
    ("reply-src-address", "응답 출발지"),
    ("reply-dst-address", "응답 목적지"),
    ("srcnat", "출발지 변환됨"),
    ("dstnat", "목적지 변환됨"),
    ("fasttrack", "FastTrack"),
    ("assured", "양방향 확인"),
    ("seen-reply", "응답 받음"),
    ("confirmed", "확정"),
    ("dying", "종료 중"),
    ("expected", "예상 연결"),
];

/// STATUS_LABELS(time 제외) 말고도 읽기 전용인 필드.
pub const READONLY_EXTRA: &[&str] = &[
    "designated-bridge-id",
    "designated-cost",
    "designated-port-id",
    "discard-transitions",
    "forward-transitions",
    "forwarding",
    "external-fdb-status",
    "edge-port",
    "edge-port-discovery",
    "hw-offload",
    "hw-offload-group",
    "learning",
    "multicast-router",
    "mvrp-applicant-state",
    "mvrp-registrar-state",
    "point-to-point-port",
    "port-id",
    "role",
    "rx-bpdu",
    "tx-bpdu",
    "rx-tc",
    "tx-tc",
    "sending-rstp",
    "topology-changes",
    "last-topology-change",
    "root-path-cost",
    "actual-path-cost",
    "local",
    "remote",
    "connection",
    "switch",
    "uptime",
    "cpu-load",
    "free-memory",
    "free-hdd-space",
];

pub const MENUS: &[MenuDef] = &[
    MenuDef {
        group: "인터페이스",
        path: "interface",
        title: "전체 인터페이스",
        columns: &["name", "type", "running", "mac-address", "comment"],
        add_fields: None,
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "인터페이스",
        path: "interface/ethernet",
        title: "유선 포트",
        columns: &["name", "default-name", "running", "mtu", "comment"],
        add_fields: None,
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "인터페이스",
        path: "interface/bridge",
        title: "브리지 (스위치 묶음)",
        columns: &["name", "protocol-mode", "vlan-filtering", "running", "comment"],
        add_fields: Some(&["name", "comment"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "인터페이스",
        path: "interface/bridge/port",
        title: "브리지 소속 포트",
        columns: &["interface", "bridge", "status", "pvid", "comment"],
        add_fields: Some(&["interface", "bridge", "comment"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "인터페이스",
        path: "interface/vlan",
        title: "VLAN",
        columns: &["name", "vlan-id", "interface", "running", "comment"],
        add_fields: Some(&["name", "vlan-id", "interface", "comment"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "인터페이스",
        path: "interface/macvlan",
        title: "가상 포트 (MACVLAN)",
        columns: &["name", "interface", "mac-address", "mode", "running"],
        add_fields: Some(&["name", "interface", "comment"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "인터페이스",
        path: "interface/list",
        title: "인터페이스 묶음",
        columns: &["name", "include", "exclude", "comment"],
        add_fields: Some(&["name", "comment"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "인터페이스",
        path: "interface/list/member",
        title: "묶음 구성원",
        columns: &["list", "interface", "comment"],
        add_fields: Some(&["list", "interface", "comment"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "VPN",
        path: "interface/wireguard",
        title: "WireGuard 인터페이스",
        columns: &["name", "listen-port", "running", "mtu"],
        add_fields: Some(&["name", "listen-port", "comment"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "VPN",
        path: "interface/wireguard/peers",
        title: "WireGuard 피어",
        columns: &["name", "interface", "allowed-address", "last-handshake", "comment"],
        add_fields: Some(&["name", "interface", "public-key", "allowed-address", "comment"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "주소·경로",
        path: "ip/address",
        title: "IP 주소",
        columns: &["address", "interface", "network", "dynamic", "comment"],
        add_fields: Some(&["address", "interface", "comment"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "주소·경로",
        path: "ip/route",
        title: "라우팅 (경로)",
        columns: &["dst-address", "gateway", "distance", "routing-table", "active", "comment"],
        add_fields: Some(&["dst-address", "gateway", "distance", "routing-table", "comment"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "주소·경로",
        path: "routing/table",
        title: "라우팅 테이블",
        columns: &["name", "fib", "dynamic", "comment"],
        add_fields: Some(&["name", "fib", "comment"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "주소·경로",
        path: "routing/rule",
        title: "라우팅 규칙",
        columns: &["src-address", "dst-address", "table", "action", "comment"],
        add_fields: Some(&["src-address", "dst-address", "action", "table", "comment"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "주소·경로",
        path: "ip/arp",
        title: "ARP (IP↔MAC 대응표)",
        columns: &["address", "mac-address", "interface", "status", "dynamic"],
        add_fields: Some(&["address", "mac-address", "interface", "comment"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "주소·경로",
        path: "ip/neighbor",
        title: "이웃 장비",
        columns: &["interface", "mac-address", "identity", "platform", "discovered-by"],
        add_fields: None,
        readonly: true,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "주소·경로",
        path: "ip/settings",
        title: "IP 전역 설정",
        columns: &[],
        add_fields: None,
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "DHCP",
        path: "ip/dhcp-client",
        title: "DHCP 클라이언트 (통신사에서 IP 받기)",
        columns: &["interface", "address", "gateway", "status", "comment"],
        add_fields: Some(&["interface", "add-default-route", "use-peer-dns", "comment"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "DHCP",
        path: "ip/dhcp-server",
        title: "DHCP 서버",
        columns: &["name", "interface", "address-pool", "lease-time"],
        add_fields: Some(&["name", "interface", "address-pool", "lease-time"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "DHCP",
        path: "ip/dhcp-server/lease",
        title: "DHCP 임대 (IP 배정)",
        columns: &["comment", "address", "mac-address", "host-name", "status", "dynamic"],
        add_fields: Some(&["comment", "address", "mac-address", "server"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "DHCP",
        path: "ip/dhcp-server/network",
        title: "DHCP 네트워크 정보",
        columns: &["address", "gateway", "dns-server", "comment"],
        add_fields: Some(&["address", "gateway", "dns-server", "comment"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "DHCP",
        path: "ip/pool",
        title: "주소 풀",
        columns: &["name", "ranges", "used", "available", "comment"],
        add_fields: Some(&["name", "ranges", "comment"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "DNS",
        path: "ip/dns",
        title: "DNS 설정",
        columns: &[],
        add_fields: None,
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "DNS",
        path: "ip/dns/static",
        title: "내부 도메인 (정적 DNS)",
        columns: &["name", "type", "address", "ttl", "comment"],
        add_fields: Some(&["name", "address", "ttl", "comment"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "방화벽",
        path: "ip/firewall/filter",
        title: "허용·차단 규칙",
        columns: &["comment", "chain", "action", "protocol", "dst-port", "in-interface"],
        add_fields: Some(&[
            "comment",
            "chain",
            "action",
            "protocol",
            "src-address",
            "dst-address",
            "dst-port",
            "in-interface",
        ]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "방화벽",
        path: "ip/firewall/nat",
        title: "주소 변환 (NAT)",
        columns: &["comment", "chain", "action", "dst-port", "to-addresses", "out-interface"],
        add_fields: Some(&[
            "comment",
            "chain",
            "action",
            "protocol",
            "dst-port",
            "in-interface",
            "to-addresses",
            "to-ports",
        ]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "방화벽",
        path: "ip/firewall/mangle",
        title: "표시 규칙 (Mangle)",
        columns: &[
            "comment",
            "chain",
            "action",
            "src-address",
            "new-connection-mark",
            "new-routing-mark",
        ],
        add_fields: Some(&["comment", "chain", "action", "src-address", "new-connection-mark", "passthrough"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "방화벽",
        path: "ip/firewall/raw",
        title: "추적 전 규칙 (Raw)",
        columns: &["comment", "chain", "action", "src-address", "dst-address"],
        add_fields: Some(&["comment", "chain", "action", "src-address", "dst-address"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "방화벽",
        path: "ip/firewall/address-list",
        title: "주소 목록",
        columns: &["list", "address", "comment", "dynamic"],
        add_fields: Some(&["list", "address", "comment"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "방화벽",
        path: "ip/firewall/connection",
        title: "현재 연결",
        columns: &["protocol", "src-address", "dst-address", "tcp-state", "orig-bytes", "repl-bytes"],
        add_fields: None,
        readonly: true,
        limit: Some(300),
        hint: "",
    },
    MenuDef {
        group: "서비스",
        path: "ip/service",
        title: "관리 서비스",
        columns: &["name", "port", "address", "disabled"],
        add_fields: None,
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "서비스",
        path: "ip/cloud",
        title: "MikroTik 클라우드 (DDNS)",
        columns: &[],
        add_fields: None,
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "서비스",
        path: "ip/upnp",
        title: "UPnP",
        columns: &[],
        add_fields: None,
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "서비스",
        path: "tool/netwatch",
        title: "주소 감시 (Netwatch)",
        columns: &["host", "status", "interval", "comment"],
        add_fields: Some(&["host", "interval", "comment"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "서비스",
        path: "queue/simple",
        title: "속도 제한 (Simple Queue)",
        columns: &["name", "target", "max-limit", "comment"],
        add_fields: Some(&["name", "target", "max-limit", "comment"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "시스템",
        path: "system/identity",
        title: "장비 이름",
        columns: &[],
        add_fields: None,
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "시스템",
        path: "system/clock",
        title: "시계·시간대",
        columns: &[],
        add_fields: None,
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "시스템",
        path: "system/ntp/client",
        title: "시간 동기화 (NTP)",
        columns: &[],
        add_fields: None,
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "시스템",
        path: "system/scheduler",
        title: "예약 작업",
        columns: &["name", "start-time", "interval", "comment"],
        add_fields: Some(&["name", "start-time", "interval", "on-event", "comment"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "시스템",
        path: "system/script",
        title: "스크립트",
        columns: &["name", "comment"],
        add_fields: Some(&["name", "source", "comment"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "시스템",
        path: "system/package",
        title: "설치된 패키지",
        columns: &["name", "version", "build-time", "disabled"],
        add_fields: None,
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "시스템",
        path: "user",
        title: "사용자",
        columns: &["name", "group", "last-logged-in", "address", "comment"],
        add_fields: Some(&["name", "group", "password", "comment"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "시스템",
        path: "user/group",
        title: "권한 그룹",
        columns: &["name", "policy"],
        add_fields: Some(&["name", "policy", "comment"]),
        readonly: false,
        limit: None,
        hint: "",
    },
    MenuDef {
        group: "시스템",
        path: "file",
        title: "파일",
        columns: &["name", "type", "size", "last-modified"],
        add_fields: None,
        readonly: false,
        limit: None,
        hint: "",
    },
];

pub const MENU_HINTS: &[(&str, &str)] = &[
    ("interface", "라우터에 있는 모든 포트와 가상 연결"),
    ("interface/ethernet", "본체에 달린 실제 랜 포트(ether1~8, SFP)"),
    (
        "interface/bridge",
        "여러 포트를 하나의 스위치처럼 묶은 것. 사무실 내부망이 여기에 묶여 있음",
    ),
    ("interface/bridge/port", "어떤 포트가 어느 브리지(내부망)에 속하는지"),
    ("interface/vlan", "한 선으로 여러 네트워크를 나눠 쓰는 가상 포트"),
    (
        "interface/macvlan",
        "한 포트에 MAC을 여러 개 붙여 회선을 여러 개처럼 쓰는 가상 포트. 같은 선에 회선을 여러 개 받을 때 씀",
    ),
    (
        "interface/list",
        "방화벽에서 한꺼번에 가리키려고 만든 인터페이스 이름표(LAN, WAN 등)",
    ),
    ("interface/list/member", "어떤 인터페이스가 어떤 이름표(LAN/WAN)에 속하는지"),
    ("interface/wireguard", "VPN 서버. 외부에서 이 포트로 접속함"),
    ("interface/wireguard/peers", "VPN에 접속할 수 있는 사람·서버 목록"),
    ("ip/address", "각 인터페이스에 붙은 IP 주소"),
    ("ip/route", "어느 목적지로 가는 패킷을 어느 게이트웨이로 보낼지 정한 길 안내표"),
    ("routing/table", "경로표 묶음. 회선별 전용 출구 경로가 여기 따로 있음"),
    ("routing/rule", "조건에 따라 다른 경로표를 쓰게 하는 규칙"),
    ("ip/arp", "IP 주소와 기기 MAC 주소의 대응표. 지금 응답하는 기기를 알 수 있음"),
    ("ip/neighbor", "같은 망에서 자신을 알려 온 네트워크 장비"),
    ("ip/settings", "라우터 전체의 IP 처리 방식"),
    ("ip/dhcp-client", "통신사 모뎀에서 공인 IP를 자동으로 받아오는 설정"),
    ("ip/dhcp-server", "사무실 기기에 내부 IP를 자동으로 나눠주는 서버"),
    ("ip/dhcp-server/lease", "어떤 기기에 어떤 IP를 줬는지. 고정하면 항상 같은 IP"),
    ("ip/dhcp-server/network", "IP를 나눠줄 때 함께 알려주는 게이트웨이·DNS"),
    ("ip/pool", "DHCP가 나눠줄 수 있는 IP 범위"),
    ("ip/dns", "라우터가 쓰는 도메인 주소 조회 서버"),
    ("ip/dns/static", "내부에서만 쓰는 도메인 이름(예: router.lan)"),
    ("ip/firewall/filter", "어떤 접속을 허용·차단할지. 위에서부터 차례로 검사함"),
    ("ip/firewall/nat", "주소를 바꿔주는 규칙. 인터넷 공유와 포트포워딩"),
    (
        "ip/firewall/mangle",
        "패킷에 표시를 붙여 경로를 고르게 하는 규칙. 회선별 출구 지정에 쓰임",
    ),
    ("ip/firewall/raw", "연결 추적 전에 먼저 걸러내는 규칙. 대량 공격 차단용"),
    ("ip/firewall/address-list", "방화벽에서 한꺼번에 가리킬 IP 묶음"),
    (
        "ip/firewall/connection",
        "지금 라우터를 지나가고 있는 연결. 검색하지 않으면 300개까지만 표시",
    ),
    ("ip/service", "라우터에 접속하는 관리 방법(웹, SSH, WinBox 등)"),
    ("ip/cloud", "MikroTik이 제공하는 고정 도메인(DDNS)"),
    ("ip/upnp", "게임기·앱이 포트포워딩을 스스로 여는 기능"),
    ("tool/netwatch", "특정 주소가 살아있는지 주기적으로 확인"),
    ("queue/simple", "기기·대역별 속도 제한"),
    ("system/identity", "라우터 이름"),
    ("system/clock", "라우터 시계와 시간대"),
    ("system/ntp/client", "인터넷 시간 서버로 시계 맞추기"),
    ("system/scheduler", "정해진 시간에 자동 실행할 작업"),
    ("system/script", "저장해 둔 명령 묶음"),
    ("system/package", "설치된 RouterOS 구성요소"),
    ("user", "라우터 관리 계정"),
    ("user/group", "계정에 줄 수 있는 권한 묶음"),
    ("file", "라우터에 저장된 파일(백업 등)"),
];

pub const FIELD_HINTS: &[(&str, &str)] = &[
    ("disabled", "끄면 지우지 않고 잠시 멈춤"),
    ("comment", "알아보기 쉽게 붙이는 이름표. 동작에는 영향 없음"),
    ("address", "IP 주소. /24 처럼 대역을 붙이기도 함"),
    ("mac-address", "기기마다 고유한 하드웨어 주소"),
    ("interface", "적용할 포트"),
    ("dst-address", "이 주소로 가는 것만 해당. 비우면 전부"),
    ("src-address", "이 주소에서 오는 것만 해당. 비우면 전부"),
    ("gateway", "패킷을 넘겨줄 다음 장비 주소"),
    ("distance", "같은 목적지 경로가 여러 개면 숫자 작은 것을 먼저 씀"),
    ("routing-table", "이 경로가 속한 경로표. main이 기본"),
    ("check-gateway", "게이트웨이가 죽으면 이 경로를 자동으로 빼고 다음 순위로 넘김"),
    ("lease-time", "기기가 IP를 받은 뒤 다시 요청할 때까지 시간"),
    ("address-pool", "나눠줄 IP 범위"),
    ("ranges", "예: 192.168.88.10-192.168.88.199"),
    ("add-default-route", "받아온 게이트웨이를 인터넷 기본 경로로 자동 등록할지"),
    ("use-peer-dns", "통신사가 알려준 DNS를 라우터가 쓸지"),
    ("servers", "직접 지정할 DNS. 비우면 통신사 DNS 사용"),
    ("allow-remote-requests", "켜면 사무실 기기가 라우터를 DNS 서버로 쓸 수 있음"),
    ("action", "조건에 맞으면 할 일"),
    ("protocol", "비우면 모든 종류"),
    ("dst-port", "예: 80, 443, 8000-8100. 프로토콜을 TCP/UDP로 정해야 함"),
    ("src-port", "보내는 쪽 포트. 보통 비워 둠"),
    ("in-interface", "이 포트로 들어온 것만. 앞에 ! 를 붙이면 \"이 포트가 아닌 것\""),
    ("out-interface", "이 포트로 나가는 것만"),
    ("in-interface-list", "LAN·WAN 같은 묶음 이름. 앞에 ! 를 붙이면 반대"),
    ("out-interface-list", "LAN·WAN 같은 묶음 이름"),
    ("src-address-list", "주소 목록에 들어 있는 곳에서 온 것만"),
    ("dst-address-list", "주소 목록에 들어 있는 곳으로 가는 것만"),
    (
        "connection-state",
        "new: 새 연결 · established: 이미 맺은 연결 · related: 관련 연결 · invalid: 잘못된 패킷",
    ),
    (
        "connection-nat-state",
        "dstnat: 포트포워딩된 연결. !dstnat 은 포트포워딩 안 된 연결",
    ),
    ("dst-address-type", "local 이면 라우터 자신의 주소로 오는 것"),
    ("to-addresses", "포트포워딩이면 받을 내부 기기 IP"),
    ("to-ports", "내부 기기의 포트. 비우면 원래 포트 그대로"),
    ("new-connection-mark", "이 연결에 붙일 이름표. 뒤 규칙에서 조건으로 씀"),
    ("new-routing-mark", "이 이름의 경로표를 쓰게 함"),
    ("passthrough", "끄면 여기서 검사를 멈춤"),
    ("log", "맞을 때마다 로그에 기록"),
    ("jump-target", "이동해서 검사할 사용자 체인 이름"),
    ("list", "같은 이름끼리 한 묶음이 됨"),
    ("timeout", "지나면 자동으로 지워짐. 비우면 영구"),
    ("allowed-address", "이 피어가 쓸 VPN 주소. 서버 피어는 뒤쪽 내부망 대역도 넣음"),
    ("public-key", "상대방 WireGuard 공개키"),
    ("listen-port", "외부에서 접속할 UDP 포트"),
    ("endpoint-address", "라우터가 먼저 접속할 상대 주소. 보통 비워 둠"),
    (
        "persistent-keepalive",
        "NAT 뒤 상대와 연결을 유지하려고 주기적으로 신호를 보냄. 예: 25s",
    ),
    ("mtu", "한 번에 보낼 수 있는 최대 크기. 보통 건드리지 않음"),
    ("arp", "IP↔MAC 응답 방식. 보통 사용"),
    ("mode", "bridge 면 같은 포트의 다른 가상 포트끼리 통신 가능"),
    ("protocol-mode", "케이블 고리(루프)로 망이 마비되는 걸 막는 방식. 보통 RSTP"),
    ("vlan-filtering", "켜면 VLAN 설정대로만 통과. 잘못 켜면 내부망이 끊김"),
    ("pvid", "태그 없이 들어온 패킷에 붙일 VLAN 번호"),
    ("fib", "켜야 이 경로표가 실제 전달에 쓰임"),
    ("port", "서비스가 기다리는 포트 번호"),
    ("group", "full: 모든 권한 · write: 설정 변경 · read: 보기만"),
    ("password", "바꾸면 이 화면이 쓰는 계정이면 .env 도 바꿔야 함"),
    ("time-zone-name", "예: Asia/Seoul"),
    ("enabled", "켜야 동작함"),
    ("ddns-enabled", "켜면 xxxx.sn.mynetname.net 주소가 생김"),
    ("ip-forward", "끄면 라우터가 패킷을 전달하지 않아 인터넷이 끊김"),
    ("rp-filter", "들어온 길이 이상한 패킷을 버림. 다중 회선이면 loose 또는 안 함"),
    ("tcp-syncookies", "SYN 폭주 공격을 받을 때 버티게 해 줌"),
    ("max-limit", "예: 10M/50M (업로드/다운로드)"),
    ("target", "제한할 IP 또는 대역"),
    ("host", "살아있는지 확인할 주소"),
    ("interval", "반복 간격. 예: 1d, 30m"),
    ("on-event", "실행할 RouterOS 명령 또는 스크립트 이름"),
    ("source", "RouterOS 명령"),
    ("start-time", "예: 03:00:00 또는 startup"),
    ("dns-server", "기기에 알려줄 DNS 주소"),
    ("name", "알아볼 이름"),
    ("ttl", "다른 기기가 이 답을 기억하는 시간"),
    ("lease-script", "IP를 줄 때마다 실행할 명령"),
    ("include", "이 묶음에 포함할 다른 묶음"),
    ("exclude", "이 묶음에서 뺄 다른 묶음"),
    ("auto-negotiation", "연결된 장비와 속도를 자동으로 맞춤"),
    ("vrf", "가상 라우터 구분. 보통 main 그대로"),
    ("cache-size", "최근 조회 결과를 기억해 둘 크기"),
    ("cache-max-ttl", "조회 결과를 최대 얼마나 기억할지"),
    ("use-doh-server", "암호화된 DNS 주소. 예: https://cloudflare-dns.com/dns-query"),
    ("verify-doh-cert", "DoH 서버 인증서를 확인. 쓰려면 인증서를 먼저 넣어야 함"),
    ("mdns-repeat-ifaces", "프린터·에어플레이 같은 기기 찾기 신호를 넘겨줄 포트"),
    ("address-list-extra-time", "DNS로 만든 주소 목록 항목을 TTL보다 더 유지할 시간"),
    ("query-server-timeout", "서버 하나가 응답을 안 할 때 기다릴 시간"),
    ("query-total-timeout", "조회 하나에 쓸 최대 시간"),
    ("max-udp-packet-size", "보통 건드리지 않음"),
    ("time-zone-autodetect", "공인 IP 위치로 시간대를 자동 설정"),
    ("arp-timeout", "IP↔MAC 대응을 기억하는 시간"),
    ("loop-protect", "케이블 고리가 생기면 포트를 잠시 막음"),
    ("max-sessions", "동시에 접속할 수 있는 수"),
    ("default-route-tables", "기본 경로를 넣을 경로표"),
    ("dhcp-options", "통신사에 보낼 정보. 보통 그대로"),
    ("use-peer-ntp", "통신사가 알려준 시간 서버로 시계를 맞춤"),
    ("inactivity-timeout", "아무 조작이 없으면 로그아웃할 시간"),
];

// ---------- 찾아보기 ----------

static FIELD_INDEX: LazyLock<HashMap<&'static str, usize>> =
    LazyLock::new(|| FIELDS.iter().enumerate().map(|(i, (k, _))| (*k, i)).collect());
static STATUS_INDEX: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| STATUS_LABELS.iter().copied().collect());
static READONLY_KEYS: LazyLock<std::collections::HashSet<&'static str>> = LazyLock::new(|| {
    STATUS_LABELS
        .iter()
        .map(|(k, _)| *k)
        .filter(|k| *k != "time")
        .chain(READONLY_EXTRA.iter().copied())
        .collect()
});

/// FIELDS 에 직접 정의된 필드.
pub fn field(key: &str) -> Option<&'static FieldDef> {
    FIELD_INDEX.get(key).map(|&i| &FIELDS[i].1)
}

/// 라우터가 채우는 상태 값이라 고칠 수 없는 필드.
pub fn is_readonly(key: &str) -> bool {
    if READONLY_KEYS.contains(key) {
        return true;
    }
    ["rx-", "tx-", "fp-", "driver-"].iter().any(|p| key.starts_with(p)) && field(key).is_none()
}

/// 화면용 필드 해석. 표에 없으면 이름을 풀어 쓴 "세부 설정" 필드.
#[derive(Clone, Debug)]
pub struct Def {
    pub label: Cow<'static, str>,
    pub kind: Option<Kind>,
    pub options: &'static [Opt],
    pub section: Section,
    /// 라우터가 채우는 상태 값.
    pub readonly: bool,
}

pub fn field_def(key: &str) -> Def {
    if let Some(d) = field(key) {
        return Def {
            label: Cow::Borrowed(d.label),
            kind: d.kind,
            options: d.options,
            section: d.section,
            readonly: d.readonly,
        };
    }
    if let Some(l) = STATUS_INDEX.get(key) {
        return Def {
            label: Cow::Borrowed(l),
            kind: None,
            options: &[],
            section: Section::Status,
            readonly: true,
        };
    }
    Def {
        label: Cow::Owned(key.replace('-', " ")),
        kind: None,
        options: &[],
        section: Section::Advanced,
        readonly: false,
    }
}

pub fn label(key: &str) -> Cow<'static, str> {
    field_def(key).label
}

pub fn section_of(key: &str) -> Section {
    let d = field_def(key);
    if is_readonly(key) || d.readonly {
        Section::Status
    } else {
        d.section
    }
}

/// 메뉴 해석. 표에 없는 경로는 "직접 입력" 메뉴.
#[derive(Clone, Debug)]
pub struct Menu {
    pub path: String,
    pub title: String,
    pub group: &'static str,
    pub columns: &'static [&'static str],
    pub add_fields: Option<&'static [&'static str]>,
    pub readonly: bool,
    pub limit: Option<usize>,
}

pub fn menu_of(path: &str) -> Menu {
    match MENUS.iter().find(|m| m.path == path) {
        Some(m) => Menu {
            path: m.path.into(),
            title: m.title.into(),
            group: m.group,
            columns: m.columns,
            add_fields: m.add_fields,
            readonly: m.readonly,
            limit: m.limit,
        },
        None => Menu {
            path: path.into(),
            title: path.into(),
            group: "직접 입력",
            columns: &[],
            add_fields: None,
            readonly: false,
            limit: None,
        },
    }
}

/// 값을 사람이 읽는 말로(선택지 이름, 예/아니오). 빈 값은 "".
pub fn display_value(key: &str, v: &str) -> String {
    if v.is_empty() {
        return String::new();
    }
    if let Some(def) = field(key) {
        if def.kind == Some(Kind::Flags) && !def.options.is_empty() {
            return v
                .split(',')
                .map(|x| def.options.iter().find(|o| o.0 == x.trim()).map(|o| o.1).unwrap_or(x))
                .collect::<Vec<_>>()
                .join(" · ");
        }
        if let Some(o) = def.options.iter().find(|o| o.0 == v) {
            return o.1.into();
        }
    }
    match v {
        "true" => "예".into(),
        "false" => "아니오".into(),
        _ => v.into(),
    }
}

/// 필드 설명. 정의에 붙은 설명이 먼저, 없으면 FIELD_HINTS.
pub fn hint_of(key: &str) -> Option<&'static str> {
    match field(key) {
        Some(d) if !d.hint.is_empty() => Some(d.hint),
        _ => FIELD_HINTS.iter().find(|(k, _)| *k == key).map(|(_, h)| *h),
    }
}

pub fn menu_hint(path: &str) -> Option<&'static str> {
    if let Some(m) = MENUS.iter().find(|m| m.path == path && !m.hint.is_empty()) {
        return Some(m.hint);
    }
    MENU_HINTS.iter().find(|(k, _)| *k == path).map(|(_, h)| *h)
}

const PRIORITY: &[&str] = &[
    "name",
    "comment",
    "disabled",
    "list",
    "address",
    "interface",
    "mac-address",
    "chain",
    "protocol",
    "src-address",
    "src-port",
    "dst-address",
    "dst-port",
    "in-interface",
    "in-interface-list",
    "out-interface",
    "out-interface-list",
    "src-address-list",
    "dst-address-list",
    "connection-state",
    "connection-nat-state",
    "dst-address-type",
    "connection-mark",
    "routing-mark",
    "action",
    "to-addresses",
    "to-ports",
    "jump-target",
    "new-connection-mark",
    "new-routing-mark",
    "new-packet-mark",
    "address-list",
    "address-list-timeout",
    "passthrough",
    "log",
    "log-prefix",
];

/// 편집 화면 정렬 순위. 자주 보는 필드가 먼저, 그다음 FIELDS 순서, 모르는 필드는 맨 뒤.
pub fn field_rank(k: &str) -> usize {
    if let Some(p) = PRIORITY.iter().position(|x| *x == k) {
        return p;
    }
    FIELD_INDEX.get(k).map(|i| 100 + i).unwrap_or(1000)
}

/// 표에 쓰는 짧은 값. chain 은 따로 줄인 말, 나머지는 표시 값에서 끝의 괄호 설명을 뗀다.
pub fn short_value(key: &str, v: &str) -> String {
    if key == "chain" {
        let s = match v {
            "input" => "라우터로 들어옴",
            "forward" => "거쳐 감",
            "output" => "라우터가 보냄",
            "srcnat" => "나갈 때 변환",
            "dstnat" => "들어올 때 변환",
            "prerouting" => "들어온 직후",
            "postrouting" => "나가기 직전",
            _ => "",
        };
        if !s.is_empty() {
            return s.into();
        }
    }
    let d = display_value(key, v);
    // 원본 정규식 /\s*\(.*\)$/ : 첫 '(' 부터 끝이 ')' 이면 그 앞 공백까지 뗀다.
    if d.ends_with(')')
        && !d.contains('\n')
        && let Some(i) = d.find('(')
    {
        return d[..i].trim_end().to_string();
    }
    d
}

const PLAIN: &[&str] = &["comment", "name", "list", "group", "time-zone-name", "policy", "skin"];

/// 고정폭 글꼴 없이 보여 줄 값(이름·메모·선택지).
pub fn is_plain_text(k: &str) -> bool {
    PLAIN.contains(&k) || field(k).is_some_and(|d| !d.options.is_empty())
}

static DUR_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+(ms|w|d|h|m|s))+$").unwrap());
static DUR_PART: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d+)(ms|w|d|h|m|s)").unwrap());

/// RouterOS 기간("1d2h", "350ms")을 "1일 2시간" 으로. 기간 모양이 아니면 None.
pub fn duration_ko(v: &str) -> Option<String> {
    if !DUR_RE.is_match(v) {
        return None;
    }
    let parts: Vec<String> = DUR_PART
        .captures_iter(v)
        .map(|c| {
            let unit = match &c[2] {
                "w" => "주",
                "d" => "일",
                "h" => "시간",
                "m" => "분",
                "s" => "초",
                _ => "밀리초",
            };
            format!("{}{unit}", &c[1])
        })
        .collect();
    Some(parts.join(" "))
}

/// 스위치로 보여 줄 값 모양.
pub fn is_bool_value(v: &str) -> bool {
    matches!(v, "true" | "false" | "yes" | "no")
}

/// 실제로 그릴 입력 방식. 정의에 없으면 원래 값(없으면 지금 값)이 참/거짓 모양일 때 스위치.
pub fn control_kind(key: &str, original: Option<&str>, value: &str) -> Kind {
    field_def(key).kind.unwrap_or(if is_bool_value(original.unwrap_or(value)) {
        Kind::Bool
    } else {
        Kind::Text
    })
}

/// 한국어 정렬(localeCompare 'ko' 근사): 숫자·기호, 한글, 그 밖(라틴 등) 순, 대소문자 무시.
pub fn ko_cmp(a: &str, b: &str) -> Ordering {
    fn class(s: &str) -> u8 {
        match s.chars().next() {
            Some(c) if ('\u{AC00}'..='\u{D7A3}').contains(&c) || ('\u{3131}'..='\u{318E}').contains(&c) => 1,
            Some(c) if c.is_alphabetic() => 2,
            _ => 0,
        }
    }
    (class(a), a.to_lowercase()).cmp(&(class(b), b.to_lowercase()))
}

/// "설정 항목 추가" 후보: 이 메뉴 기록에 나온 필드(방화벽 규칙이면 조건·동작 필드 전부) + 메모·사용, 이미 있거나 읽기 전용인 것 제외.
pub fn candidate_keys(path: &str, present: &[String], sample: &[String]) -> Vec<String> {
    let firewall = path.starts_with("ip/firewall/") && path != "ip/firewall/address-list";
    let mut pool: Vec<String> = Vec::new();
    let mut push = |k: &str| {
        if !pool.iter().any(|x| x == k) {
            pool.push(k.to_string());
        }
    };
    for k in sample {
        push(k);
    }
    if firewall {
        for (k, d) in FIELDS {
            if matches!(d.section, Section::Match | Section::Action) {
                push(k);
            }
        }
    }
    push("comment");
    push("disabled");
    let mut out: Vec<String> = pool
        .into_iter()
        .filter(|k| !present.contains(k) && !is_readonly(k) && k != "port_" && k != "layer7_protocol")
        .collect();
    out.sort_by(|a, b| ko_cmp(&label(a), &label(b)));
    out
}

/// 필드들을 화면 묶음별로(정렬 순위대로). 상태 묶음은 넣지 않는다.
pub fn group_by_section(keys: &[String]) -> Vec<(Section, Vec<String>)> {
    let mut sorted: Vec<&String> = keys.iter().collect();
    sorted.sort_by_key(|k| field_rank(k));
    SECTION_ORDER
        .iter()
        .filter(|s| **s != Section::Status)
        .map(|s| {
            (
                *s,
                sorted
                    .iter()
                    .filter(|k| section_of(k) == *s)
                    .map(|k| (*k).clone())
                    .collect::<Vec<_>>(),
            )
        })
        .filter(|(_, ks)| !ks.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_are_complete() {
        // 원본 schema.ts 와 같은 개수(하나라도 빠지면 실패).
        assert_eq!(FIELDS.len(), 217);
        assert_eq!(STATUS_LABELS.len(), 109);
        assert_eq!(READONLY_KEYS.len(), 143);
        assert_eq!(MENUS.len(), 44);
        assert_eq!(MENU_HINTS.len(), 44);
        assert_eq!(FIELD_HINTS.len(), 93);
        assert_eq!(ACTION_OPTIONS.len(), 21);
        assert_eq!(CHAIN_OPTIONS.len(), 7);
        assert_eq!(PROTOCOL_OPTIONS.len(), 7);
        assert_eq!(CONN_STATE_OPTIONS.len(), 5);
        // 모든 메뉴에 설명이 있다.
        assert!(MENUS.iter().all(|m| menu_hint(m.path).is_some()));
    }

    #[test]
    fn readonly() {
        assert!(is_readonly(".id"));
        assert!(is_readonly("running"));
        assert!(!is_readonly("time"));
        assert!(is_readonly("rx-byte"));
        assert!(is_readonly("tx-whatever"));
        assert!(is_readonly("driver-rx-byte"));
        assert!(!is_readonly("tx-flow-control"));
        assert!(is_readonly("uptime"));
        assert!(!is_readonly("comment"));
    }

    #[test]
    fn defs_and_sections() {
        assert_eq!(field_def("chain").label, "적용 위치");
        assert_eq!(field_def("chain").kind, Some(Kind::Enum));
        assert_eq!(field_def("running").label, "동작 중");
        assert!(field_def("running").readonly);
        assert_eq!(field_def("some-new-thing").label, "some new thing");
        assert_eq!(section_of("some-new-thing"), Section::Advanced);
        assert_eq!(section_of("bytes"), Section::Status);
        assert_eq!(section_of("action"), Section::Action);
        assert_eq!(Section::Advanced.title(), "세부 설정");
    }

    #[test]
    fn menus() {
        let m = menu_of("ip/firewall/filter");
        assert_eq!(m.title, "허용·차단 규칙");
        assert_eq!(m.add_fields.unwrap().len(), 8);
        let x = menu_of("routing/bgp/connection");
        assert_eq!(x.group, "직접 입력");
        assert_eq!(x.title, "routing/bgp/connection");
        assert_eq!(menu_of("ip/firewall/connection").limit, Some(300));
        assert!(menu_of("ip/neighbor").readonly);
    }

    #[test]
    fn display() {
        assert_eq!(display_value("action", "accept"), "허용");
        assert_eq!(display_value("connection-state", "established,related"), "맺은 연결 · 관련 연결");
        assert_eq!(display_value("connection-state", "new,weird"), "새 연결 · weird");
        assert_eq!(display_value("x", "true"), "예");
        assert_eq!(display_value("x", "false"), "아니오");
        assert_eq!(display_value("x", ""), "");
        assert_eq!(display_value("x", "yes"), "yes");
        assert_eq!(display_value("check-gateway", "ping"), "ping으로 확인");
    }

    #[test]
    fn short() {
        assert_eq!(short_value("chain", "forward"), "거쳐 감");
        assert_eq!(short_value("chain", "custom"), "custom");
        assert_eq!(short_value("action", "drop"), "차단");
        assert_eq!(short_value("action", "accept"), "허용");
        assert_eq!(short_value("protocol", "tcp"), "TCP");
    }

    #[test]
    fn hints_and_rank() {
        assert_eq!(hint_of("disabled"), Some("끄면 지우지 않고 잠시 멈춤"));
        assert_eq!(hint_of("frame-types"), None);
        assert_eq!(menu_hint("ip/dns"), Some("라우터가 쓰는 도메인 주소 조회 서버"));
        assert_eq!(field_rank("name"), 0);
        assert_eq!(field_rank("log-prefix"), PRIORITY.len() - 1);
        assert_eq!(field_rank("mac-address"), 6);
        assert_eq!(field_rank("group"), 100 + 7);
        assert_eq!(field_rank("zzz"), 1000);
    }

    #[test]
    fn plain_and_duration() {
        assert!(is_plain_text("comment"));
        assert!(is_plain_text("action"));
        assert!(!is_plain_text("address"));
        assert_eq!(duration_ko("1d2h30m").as_deref(), Some("1일 2시간 30분"));
        assert_eq!(duration_ko("350ms").as_deref(), Some("350밀리초"));
        assert_eq!(duration_ko("2w").as_deref(), Some("2주"));
        assert_eq!(duration_ko("10s").as_deref(), Some("10초"));
        assert_eq!(duration_ko("00:10:00"), None);
        assert_eq!(duration_ko(""), None);
        assert_eq!(duration_ko("1d x"), None);
    }

    #[test]
    fn kinds() {
        assert_eq!(control_kind("log", None, ""), Kind::Bool);
        assert_eq!(control_kind("whatever", Some("yes"), ""), Kind::Bool);
        assert_eq!(control_kind("whatever", None, "false"), Kind::Bool);
        assert_eq!(control_kind("whatever", Some(""), "true"), Kind::Text);
        assert_eq!(control_kind("connection-state", None, ""), Kind::Flags);
        assert_eq!(control_kind("in-interface", None, ""), Kind::Iface);
    }

    #[test]
    fn candidates() {
        let present = vec!["comment".to_string(), "chain".to_string()];
        let c = candidate_keys("ip/firewall/filter", &present, &["running".into(), "foo".into()]);
        assert!(c.contains(&"action".to_string()));
        assert!(c.contains(&"foo".to_string()));
        assert!(c.contains(&"disabled".to_string()));
        assert!(!c.contains(&"comment".to_string()));
        assert!(!c.contains(&"running".to_string()));
        assert!(!c.contains(&"port_".to_string()));
        assert!(!c.contains(&"layer7_protocol".to_string()));
        let d = candidate_keys("ip/firewall/address-list", &[], &[]);
        assert_eq!(d, vec!["comment".to_string(), "disabled".to_string()]);
        assert_eq!(ko_cmp("메모", "사용"), Ordering::Less);
        assert_eq!(ko_cmp("사용", "MTU"), Ordering::Less);
    }

    #[test]
    fn grouping() {
        let keys: Vec<String> = ["action", "comment", "chain", "mtu", "running"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let g = group_by_section(&keys);
        assert_eq!(g[0], (Section::Basic, vec!["comment".to_string()]));
        assert_eq!(g[1], (Section::Match, vec!["chain".to_string()]));
        assert_eq!(g[2], (Section::Action, vec!["action".to_string()]));
        assert_eq!(g[3], (Section::Advanced, vec!["mtu".to_string()]));
        assert_eq!(g.len(), 4);
    }
}
