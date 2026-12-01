export type Kind = 'text' | 'bool' | 'enum' | 'flags' | 'iface' | 'ifaceList' | 'addrList' | 'secret' | 'longtext'
export type Option = [value: string, label: string, desc?: string]
export type Section = 'basic' | 'match' | 'action' | 'advanced' | 'status'

export type FieldDef = {
  label: string
  kind?: Kind
  options?: Option[]
  section?: Section
  readonly?: boolean
  hint?: string
}

export type MenuDef = {
  path: string
  title: string
  group: string
  columns: string[]
  addFields?: string[]
  readonly?: boolean
  limit?: number
  hint?: string
}

export const SECTION_TITLE: Record<Section, string> = {
  basic: '기본',
  match: '조건',
  action: '동작',
  advanced: '세부 설정',
  status: '현재 상태',
}

export const ACTION_OPTIONS: Option[] = [
  ['accept', '허용', '조건에 맞으면 통과시키고 검사를 끝냄'],
  ['drop', '차단 (응답 없음)', '조용히 버림. 상대는 시간 초과로 알게 됨'],
  ['reject', '거부 (응답 보냄)', '버리고 거부했다고 바로 알려 줌'],
  ['fasttrack-connection', '빠른 경로', '이미 허용된 연결을 방화벽 검사 없이 빠르게 처리'],
  ['dst-nat', '포트포워딩 (목적지 변환)', '들어온 접속을 내부 기기 주소·포트로 넘김'],
  ['src-nat', '출발지 주소 변환', '나가는 패킷의 출발지를 지정한 주소로 바꿈'],
  ['masquerade', '공인 IP로 바꿔 내보내기', '내부 기기가 인터넷을 쓸 수 있게 하는 공유 설정'],
  ['redirect', '라우터로 돌리기', '목적지를 라우터 자신으로 바꿈 (프록시·DNS 강제 등)'],
  ['netmap', '대역 1:1 변환', '주소 대역 전체를 다른 대역으로 1:1 대응'],
  ['mark-connection', '연결에 표시', '연결에 이름표를 붙여 뒤 규칙의 조건으로 씀'],
  ['mark-routing', '경로 표시', '이 이름의 경로표로 보내게 함 (회선 지정)'],
  ['mark-packet', '패킷 표시', '패킷에 이름표를 붙임 (속도 제한 등에 씀)'],
  ['change-mss', 'MSS 바꾸기', 'TCP 최대 조각 크기를 조정'],
  ['add-src-to-address-list', '출발지를 목록에 추가', '보낸 쪽 IP를 주소 목록에 넣음 (차단 목록 만들기)'],
  ['add-dst-to-address-list', '목적지를 목록에 추가', '받는 쪽 IP를 주소 목록에 넣음'],
  ['jump', '다른 체인으로 이동', '사용자 체인으로 가서 그쪽 규칙을 검사'],
  ['return', '원래 체인으로 복귀', '점프해 온 체인으로 돌아감'],
  ['passthrough', '통과 (집계만)', '아무것도 안 하고 횟수만 셈'],
  ['log', '기록만', '로그만 남기고 다음 규칙으로'],
  ['tarpit', '붙잡아 두기', '공격 연결을 붙잡아 상대 자원을 소모시킴'],
  ['notrack', '연결 추적 안 함', '연결 추적 없이 처리 (Raw 전용)'],
]
export const CHAIN_OPTIONS: Option[] = [
  ['input', '라우터로 들어오는 접속', '라우터 자신이 받는 접속 (관리 화면, VPN, DNS 등)'],
  ['forward', '라우터를 거쳐 가는 접속', '내부 기기 ↔ 인터넷처럼 라우터를 지나가는 접속'],
  ['output', '라우터가 내보내는 접속', '라우터 자신이 밖으로 보내는 접속'],
  ['srcnat', '나가는 주소 변환', '밖으로 나갈 때 출발지 주소를 바꾸는 단계'],
  ['dstnat', '들어오는 주소 변환', '들어올 때 목적지 주소를 바꾸는 단계 (포트포워딩)'],
  ['prerouting', '들어온 직후', '경로를 정하기 전, 가장 먼저 보는 단계'],
  ['postrouting', '나가기 직전', '경로가 정해진 뒤 마지막으로 보는 단계'],
]
export const PROTOCOL_OPTIONS: Option[] = [
  ['', '모든 프로토콜', '종류를 가리지 않음'],
  ['tcp', 'TCP', '웹·SSH·대부분의 서비스'],
  ['udp', 'UDP', 'DNS·VPN·게임·영상통화'],
  ['icmp', 'ICMP', 'ping 같은 진단 신호'],
  ['gre', 'GRE', '일부 VPN 터널'],
  ['ipsec-esp', 'IPsec ESP', 'IPsec VPN 암호화 패킷'],
  ['ospf', 'OSPF', '라우터끼리 경로 교환'],
]
export const CONN_STATE_OPTIONS: Option[] = [
  ['new', '새 연결', '처음 맺으려는 연결'],
  ['established', '맺은 연결', '이미 양쪽이 주고받는 연결'],
  ['related', '관련 연결', '기존 연결에서 파생된 연결 (FTP 데이터 등)'],
  ['untracked', '추적 안 함', 'Raw에서 추적을 끈 연결'],
  ['invalid', '잘못된 패킷', '어느 연결에도 속하지 않는 비정상 패킷'],
]

export const FIELDS: Record<string, FieldDef> = {
  // 기본
  name: { label: '이름', section: 'basic' },
  comment: { label: '메모', section: 'basic' },
  disabled: { label: '사용', kind: 'bool', section: 'basic' },
  list: { label: '목록 이름', section: 'basic', kind: 'addrList' },
  address: { label: '주소', section: 'basic' },
  interface: { label: '인터페이스', kind: 'iface', section: 'basic' },
  'mac-address': { label: 'MAC 주소', section: 'basic' },
  group: { label: '권한 그룹', section: 'basic' },
  password: { label: '비밀번호', kind: 'secret', section: 'basic' },
  server: { label: 'DHCP 서버', section: 'basic' },
  bridge: { label: '브리지', kind: 'iface', section: 'basic' },
  'listen-port': { label: '수신 포트', section: 'basic' },
  'public-key': { label: '공개키', section: 'basic' },
  'private-key': { label: '개인키', kind: 'secret', section: 'advanced' },
  'preshared-key': { label: '사전 공유키', kind: 'secret', section: 'advanced' },
  'allowed-address': { label: '허용 주소', section: 'basic' },
  'endpoint-address': { label: '상대 주소', section: 'advanced' },
  'endpoint-port': { label: '상대 포트', section: 'advanced' },
  'persistent-keepalive': { label: '연결 유지 주기', section: 'advanced' },
  'client-allowed-address': { label: '클라이언트 허용 주소', section: 'advanced' },
  'client-endpoint': { label: '클라이언트 접속 주소', section: 'advanced' },
  'client-dns': { label: '클라이언트 DNS', section: 'advanced' },
  'client-listen-port': { label: '클라이언트 포트', section: 'advanced' },
  'client-keepalive': { label: '클라이언트 연결 유지', section: 'advanced' },
  port: { label: '포트', section: 'basic' },
  proto: { label: '프로토콜', section: 'basic' },
  'max-sessions': { label: '최대 동시 접속', section: 'advanced' },
  certificate: { label: '인증서', section: 'advanced' },
  'tls-version': { label: 'TLS 버전', section: 'advanced' },
  vrf: { label: 'VRF', section: 'advanced' },
  mtu: { label: 'MTU', section: 'advanced' },
  arp: { label: 'ARP', kind: 'enum', options: [['enabled', '사용', '보통 이 값'], ['disabled', '사용 안 함', '정적 ARP만 통신 가능'], ['proxy-arp', '프록시 ARP', '다른 망 주소도 대신 응답'], ['reply-only', '응답만', 'ARP 표에 있는 기기만 통신 가능 (보안용)'], ['local-proxy-arp', '로컬 프록시 ARP', '같은 포트 기기끼리도 라우터를 거치게 함']], section: 'advanced' },
  'arp-timeout': { label: 'ARP 유지 시간', section: 'advanced' },
  'loop-protect': { label: '루프 방지', kind: 'enum', options: [['default', '기본값', '인터페이스 종류에 맞게 자동'], ['on', '켜기', '케이블 고리를 감지하면 포트를 잠시 끔'], ['off', '끄기']], section: 'advanced' },
  'loop-protect-disable-time': { label: '루프 감지 시 차단 시간', section: 'advanced' },
  'loop-protect-send-interval': { label: '루프 감지 주기', section: 'advanced' },

  // 주소 · 라우팅
  'dst-address': { label: '목적지 주소', section: 'match' },
  'src-address': { label: '출발지 주소', section: 'match' },
  gateway: { label: '게이트웨이', section: 'basic' },
  distance: { label: '우선순위 (작을수록 먼저)', section: 'basic' },
  'routing-table': { label: '라우팅 테이블', section: 'basic' },
  'check-gateway': { label: '게이트웨이 감시', kind: 'enum', options: [['', '안 함', '게이트웨이가 죽어도 경로를 유지'], ['ping', 'ping으로 확인', '10초마다 ping, 응답 없으면 경로를 뺌 (장애 전환용)'], ['arp', 'ARP로 확인', '같은 망 게이트웨이에 ARP로 확인'], ['bfd', 'BFD로 확인', 'BFD 프로토콜로 빠르게 감지']], section: 'advanced' },
  scope: { label: '범위 (scope)', section: 'advanced' },
  'target-scope': { label: '대상 범위 (target-scope)', section: 'advanced' },
  'pref-src': { label: '우선 출발지 주소', section: 'advanced' },
  network: { label: '네트워크', section: 'basic' },
  fib: { label: '실제 경로표에 반영', section: 'basic' },
  table: { label: '라우팅 테이블', section: 'action' },

  // DHCP
  'address-pool': { label: '주소 풀', section: 'basic' },
  'lease-time': { label: '임대 기간', section: 'basic' },
  'lease-script': { label: '임대 시 실행 스크립트', kind: 'longtext', section: 'advanced' },
  'address-lists': { label: '등록할 주소 목록', section: 'advanced' },
  'dynamic-lease-identifiers': { label: '기기 식별 기준', section: 'advanced' },
  'use-radius': { label: 'RADIUS 사용', kind: 'enum', options: [['no', '안 함', '보통 이 값'], ['yes', '사용', 'RADIUS 서버에 물어보고 IP를 줌'], ['accounting', '과금만', '사용량 기록만 RADIUS로 보냄']], section: 'advanced' },
  'use-reconfigure': { label: '재설정 메시지 사용', kind: 'bool', section: 'advanced' },
  'support-broadband-tr101': { label: 'TR-101 지원', kind: 'bool', section: 'advanced' },
  'client-id': { label: '클라이언트 ID', section: 'advanced' },
  'dhcp-option': { label: 'DHCP 옵션', section: 'advanced' },
  'dns-server': { label: 'DNS 서버', section: 'basic' },
  'ntp-server': { label: 'NTP 서버', section: 'advanced' },
  'wins-server': { label: 'WINS 서버', section: 'advanced' },
  'caps-manager': { label: 'CAPsMAN 주소', section: 'advanced' },
  netmask: { label: '서브넷 마스크', section: 'advanced' },
  domain: { label: '도메인', section: 'advanced' },
  ranges: { label: '주소 범위', section: 'basic' },
  'next-pool': { label: '다 쓰면 넘어갈 풀', section: 'advanced' },
  'add-default-route': { label: '기본 경로 자동 추가', kind: 'enum', options: [['yes', '추가', '받은 게이트웨이를 인터넷 기본 경로로 등록'], ['no', '안 함', '경로는 직접 관리 (다중 회선이면 보통 이 값)'], ['special-classless', '특수 클래스리스', '통신사가 보낸 경로 옵션까지 반영']], section: 'basic' },
  'default-route-distance': { label: '기본 경로 우선순위', section: 'advanced' },
  'default-route-tables': { label: '기본 경로 테이블', section: 'advanced' },
  'use-peer-dns': { label: '통신사 DNS 사용', kind: 'bool', section: 'basic' },
  'use-peer-ntp': { label: '통신사 시간 서버 사용', kind: 'bool', section: 'advanced' },
  'dhcp-options': { label: '보낼 DHCP 옵션', section: 'advanced' },
  'allow-reconfigure': { label: '재설정 허용', kind: 'bool', section: 'advanced' },
  'use-broadcast': { label: '브로드캐스트 사용', section: 'advanced' },

  // DNS
  servers: { label: 'DNS 서버', section: 'basic' },
  'allow-remote-requests': { label: '내부 기기 DNS 질의에 응답', kind: 'bool', section: 'basic' },
  'cache-size': { label: '캐시 크기 (KiB)', section: 'advanced' },
  'cache-max-ttl': { label: '캐시 최대 보관', section: 'advanced' },
  'use-doh-server': { label: 'DNS over HTTPS 서버', section: 'advanced' },
  'verify-doh-cert': { label: 'DoH 인증서 검증', kind: 'bool', section: 'advanced' },
  'doh-max-concurrent-queries': { label: 'DoH 최대 동시 질의', section: 'advanced' },
  'doh-max-server-connections': { label: 'DoH 최대 연결', section: 'advanced' },
  'doh-timeout': { label: 'DoH 제한 시간', section: 'advanced' },
  'max-concurrent-queries': { label: '최대 동시 질의', section: 'advanced' },
  'max-concurrent-tcp-sessions': { label: '최대 TCP 세션', section: 'advanced' },
  'max-udp-packet-size': { label: '최대 UDP 패킷 크기', section: 'advanced' },
  'query-server-timeout': { label: '서버당 질의 제한 시간', section: 'advanced' },
  'query-total-timeout': { label: '전체 질의 제한 시간', section: 'advanced' },
  'address-list-extra-time': { label: '주소 목록 추가 유지 시간', section: 'advanced' },
  'mdns-repeat-ifaces': { label: 'mDNS 중계 인터페이스', section: 'advanced' },
  ttl: { label: '유지 시간 (TTL)', section: 'basic' },
  regexp: { label: '이름 패턴 (정규식)', section: 'basic' },
  'match-subdomain': { label: '하위 도메인 포함', kind: 'bool', section: 'basic' },
  cname: { label: 'CNAME 대상', section: 'basic' },
  'forward-to': { label: '전달할 DNS 서버', section: 'basic' },

  // 방화벽 조건
  chain: { label: '적용 위치', kind: 'enum', options: CHAIN_OPTIONS, section: 'match' },
  protocol: { label: '프로토콜', kind: 'enum', options: PROTOCOL_OPTIONS, section: 'match' },
  'frame-types': { label: '허용 프레임', kind: 'enum', options: [['admit-all', '모두 허용', '태그 있는/없는 프레임 모두'], ['admit-only-untagged-and-priority-tagged', '태그 없는 것만', '일반 기기가 꽂히는 포트'], ['admit-only-vlan-tagged', 'VLAN 태그 있는 것만', '스위치끼리 잇는 트렁크 포트']], section: 'advanced' },
  edge: { label: '종단 포트', kind: 'enum', options: [['auto', '자동', '보통 이 값'], ['yes', '예', 'PC 등 끝 기기만 연결 (즉시 통신)'], ['no', '아니오', '다른 스위치가 연결될 수 있음'], ['no-discover', '아니오 (감지 안 함)'], ['yes-discover', '예 (감지)']], section: 'advanced' },
  mode: { label: '모드', kind: 'enum', options: [['bridge', '브리지', '같은 실제 포트의 가상 포트끼리 통신 가능'], ['private', '격리', '가상 포트끼리 통신 불가']], section: 'advanced' },
  type: { label: '종류', kind: 'enum', options: [['A', 'A (IPv4 주소)', '이름 → IPv4'], ['AAAA', 'AAAA (IPv6 주소)'], ['CNAME', 'CNAME (별칭)', '다른 이름으로 연결'], ['FWD', '전달', '특정 DNS 서버로 넘김'], ['MX', 'MX (메일)'], ['TXT', 'TXT (텍스트)']], section: 'basic' },
  'dst-port': { label: '목적지 포트', section: 'match' },
  'src-port': { label: '출발지 포트', section: 'match' },
  port_: { label: '포트', section: 'match' },
  'in-interface': { label: '들어온 인터페이스', kind: 'iface', section: 'match' },
  'out-interface': { label: '나가는 인터페이스', kind: 'iface', section: 'match' },
  'in-interface-list': { label: '들어온 인터페이스 묶음', kind: 'ifaceList', section: 'match' },
  'out-interface-list': { label: '나가는 인터페이스 묶음', kind: 'ifaceList', section: 'match' },
  'src-address-list': { label: '출발지 주소 목록', kind: 'addrList', section: 'match' },
  'dst-address-list': { label: '목적지 주소 목록', kind: 'addrList', section: 'match' },
  'src-address-type': { label: '출발지 주소 유형', section: 'match' },
  'dst-address-type': { label: '목적지 주소 유형', kind: 'enum', options: [['', '상관없음'], ['local', '라우터 자신', '라우터의 어떤 IP로 오든 해당 (공인 IP가 바뀌어도 동작)'], ['unicast', '유니캐스트', '한 기기에게 가는 일반 패킷'], ['broadcast', '브로드캐스트', '망 전체에 뿌리는 패킷'], ['multicast', '멀티캐스트', '여러 기기 그룹에게 가는 패킷']], section: 'match' },
  'connection-state': { label: '연결 상태', kind: 'flags', options: CONN_STATE_OPTIONS, section: 'match' },
  'connection-nat-state': { label: '주소 변환 상태', kind: 'enum', options: [['', '상관없음'], ['dstnat', '포트포워딩된 연결', '들어오면서 목적지가 바뀐 연결'], ['!dstnat', '포트포워딩 안 된 연결', 'WAN에서 들어온 원치 않는 접속을 막을 때 씀'], ['srcnat', '출발지 변환된 연결'], ['!srcnat', '출발지 변환 안 된 연결']], section: 'match' },
  'connection-mark': { label: '연결 표시', section: 'match' },
  'routing-mark': { label: '경로 표시', section: 'match' },
  'packet-mark': { label: '패킷 표시', section: 'match' },
  'ipsec-policy': { label: 'IPsec 정책', kind: 'enum', options: [['', '상관없음'], ['in,ipsec', 'IPsec으로 들어온 것', 'IPsec 터널을 통해 들어온 패킷'], ['out,ipsec', 'IPsec으로 나갈 것', 'IPsec 터널로 나갈 패킷'], ['in,none', 'IPsec 아닌 수신'], ['out,none', 'IPsec 아닌 송신', 'IPsec 터널로 나가지 않는 패킷 (NAT 예외에 씀)']], section: 'match' },
  'icmp-options': { label: 'ICMP 종류', section: 'match' },
  'tcp-flags': { label: 'TCP 플래그', section: 'match' },
  'connection-limit': { label: '연결 수 제한', section: 'match' },
  limit: { label: '속도 제한', section: 'match' },
  'dst-limit': { label: '목적지별 속도 제한', section: 'match' },
  layer7_protocol: { label: 'L7 프로토콜', section: 'match' },
  'layer7-protocol': { label: 'L7 프로토콜', section: 'match' },
  'content': { label: '내용 포함', section: 'match' },
  'time': { label: '적용 시간대', section: 'match' },
  'hotspot': { label: '핫스팟', section: 'match' },
  'nth': { label: 'N번째마다', section: 'match' },
  'per-connection-classifier': { label: '연결별 분배', section: 'match' },
  'src-mac-address': { label: '출발지 MAC', section: 'match' },

  // 방화벽 동작
  action: { label: '동작', kind: 'enum', options: ACTION_OPTIONS, section: 'action' },
  'to-addresses': { label: '바꿀 주소', section: 'action' },
  'to-ports': { label: '바꿀 포트', section: 'action' },
  'new-connection-mark': { label: '붙일 연결 표시', section: 'action' },
  'new-routing-mark': { label: '붙일 경로 표시', section: 'action' },
  'new-packet-mark': { label: '붙일 패킷 표시', section: 'action' },
  passthrough: { label: '다음 규칙도 계속 검사', kind: 'bool', section: 'action' },
  'jump-target': { label: '이동할 체인', section: 'action' },
  'address-list': { label: '추가할 주소 목록', kind: 'addrList', section: 'action' },
  'address-list-timeout': { label: '목록 유지 시간', section: 'action' },
  log: { label: '로그 남기기', kind: 'bool', section: 'action' },
  'log-prefix': { label: '로그 머리말', section: 'action' },
  'reject-with': { label: '거부 응답 종류', section: 'action' },
  timeout: { label: '유지 시간', section: 'basic' },

  // 브리지·포트
  'protocol-mode': { label: '루프 방지 방식', kind: 'enum', options: [['none', '안 함', '케이블 고리가 생기면 망이 마비될 수 있음'], ['stp', 'STP', '오래된 방식, 전환이 느림'], ['rstp', 'RSTP', '보통 이 값. 빠르게 고리를 차단'], ['mstp', 'MSTP', 'VLAN별로 따로 계산']], section: 'advanced' },
  'vlan-filtering': { label: 'VLAN 필터링', kind: 'bool', section: 'advanced' },
  'igmp-snooping': { label: 'IGMP 스누핑', kind: 'bool', section: 'advanced' },
  'dhcp-snooping': { label: 'DHCP 스누핑', kind: 'bool', section: 'advanced' },
  'fast-forward': { label: '빠른 전달', kind: 'bool', section: 'advanced' },
  'auto-mac': { label: 'MAC 자동 선택', kind: 'bool', section: 'advanced' },
  'admin-mac': { label: '고정 MAC', section: 'advanced' },
  'ageing-time': { label: 'MAC 기억 시간', section: 'advanced' },
  priority: { label: '우선순위', section: 'advanced' },
  pvid: { label: '기본 VLAN ID', section: 'advanced' },
  'ingress-filtering': { label: '수신 필터링', kind: 'bool', section: 'advanced' },
  horizon: { label: '수평 분할', section: 'advanced' },
  hw: { label: '하드웨어 가속', kind: 'bool', section: 'advanced' },
  'vlan-id': { label: 'VLAN ID', section: 'basic' },
  'bpdu-guard': { label: 'BPDU 보호', kind: 'bool', section: 'advanced' },
  trusted: { label: '신뢰 포트 (DHCP)', kind: 'bool', section: 'advanced' },
  include: { label: '포함할 묶음', section: 'basic' },
  exclude: { label: '제외할 묶음', section: 'basic' },
  'auto-negotiation': { label: '속도 자동 협상', kind: 'bool', section: 'advanced' },
  speed: { label: '속도', section: 'advanced' },
  'full-duplex': { label: '전이중', kind: 'bool', section: 'advanced' },
  advertise: { label: '알릴 속도', section: 'advanced' },
  'tx-flow-control': { label: '송신 흐름 제어', section: 'advanced' },
  'rx-flow-control': { label: '수신 흐름 제어', section: 'advanced' },
  bandwidth: { label: '대역폭 제한', section: 'advanced' },

  // 시스템
  'time-zone-name': { label: '시간대', section: 'basic' },
  'time-zone-autodetect': { label: '시간대 자동 감지', kind: 'bool', section: 'basic' },
  date: { label: '날짜', section: 'basic' },
  enabled: { label: '사용', kind: 'bool', section: 'basic' },
  'start-time': { label: '시작 시각', section: 'basic' },
  'start-date': { label: '시작 날짜', section: 'basic' },
  interval: { label: '반복 주기', section: 'basic' },
  'on-event': { label: '실행할 내용', kind: 'longtext', section: 'basic' },
  source: { label: '스크립트 내용', kind: 'longtext', section: 'basic' },
  policy: { label: '권한', section: 'advanced' },
  'dont-require-permissions': { label: '권한 검사 생략', kind: 'bool', section: 'advanced' },
  skin: { label: '화면 구성', section: 'advanced' },
  'inactivity-timeout': { label: '자동 로그아웃 시간', section: 'advanced' },
  'inactivity-policy': { label: '자동 로그아웃 방식', section: 'advanced' },
  'ddns-enabled': { label: 'DDNS 사용', kind: 'enum', options: [['auto', '자동', 'Back To Home 등 필요할 때만 켬'], ['yes', '사용', '고정 도메인으로 공인 IP를 계속 갱신'], ['no', '안 함']], section: 'basic' },
  'ddns-update-interval': { label: 'DDNS 갱신 주기', section: 'advanced' },
  'update-time': { label: '시간 동기화', kind: 'bool', section: 'basic' },
  'back-to-home-vpn': { label: 'Back To Home VPN', section: 'advanced' },
  'allow-disable-external-interface': { label: '외부 인터페이스 끄기 허용', kind: 'bool', section: 'advanced' },
  'show-dummy-rule': { label: '더미 규칙 표시', kind: 'bool', section: 'advanced' },
  host: { label: '감시 대상 주소', section: 'basic' },
  'up-script': { label: '살아났을 때 실행', kind: 'longtext', section: 'advanced' },
  'down-script': { label: '죽었을 때 실행', kind: 'longtext', section: 'advanced' },
  target: { label: '대상', section: 'basic' },
  'max-limit': { label: '최대 속도 (업/다운)', section: 'basic' },
  'limit-at': { label: '보장 속도 (업/다운)', section: 'advanced' },
  'burst-limit': { label: '순간 최대 속도', section: 'advanced' },
  queue: { label: '큐 종류', section: 'advanced' },
  parent: { label: '상위 큐', section: 'advanced' },
  'ip-forward': { label: 'IP 전달', kind: 'bool', section: 'basic' },
  'rp-filter': { label: '역경로 필터', kind: 'enum', options: [['no', '안 함', '다중 회선·장애 전환이면 보통 이 값'], ['strict', '엄격', '들어온 포트로 돌아갈 수 없는 패킷은 버림 (다중 회선에서 문제)'], ['loose', '느슨', '어느 경로로든 돌아갈 수 있으면 통과']], section: 'basic' },
  'tcp-syncookies': { label: 'SYN 쿠키 (SYN 폭주 방어)', kind: 'bool', section: 'basic' },
  'allow-fast-path': { label: '빠른 경로 허용', kind: 'bool', section: 'advanced' },
  'accept-redirects': { label: '리다이렉트 수락', kind: 'bool', section: 'advanced' },
  'accept-source-route': { label: '소스 라우팅 수락', kind: 'bool', section: 'advanced' },
  'send-redirects': { label: '리다이렉트 보내기', kind: 'bool', section: 'advanced' },
  'secure-redirects': { label: '안전한 리다이렉트만', kind: 'bool', section: 'advanced' },
  'icmp-rate-limit': { label: 'ICMP 속도 제한', section: 'advanced' },
  'icmp-rate-mask': { label: 'ICMP 제한 대상', section: 'advanced' },
  'icmp-errors-use-inbound-interface-address': { label: 'ICMP 오류에 수신 주소 사용', kind: 'bool', section: 'advanced' },
  'max-neighbor-entries': { label: '최대 이웃 항목', section: 'advanced' },
  'ipv4-multipath-hash-policy': { label: '다중 경로 분배 기준', section: 'advanced' },
  'tcp-timestamps': { label: 'TCP 타임스탬프', section: 'advanced' },
  'sfp-shutdown-temperature': { label: 'SFP 과열 차단 온도', section: 'advanced' },
  'sfp-rate-select': { label: 'SFP 속도 선택', section: 'advanced' },
  'sfp-ignore-rx-los': { label: 'SFP 신호 없음 무시', kind: 'bool', section: 'advanced' },
  contents: { label: '내용', kind: 'longtext', section: 'basic' },
}

export const STATUS_LABELS: Record<string, string> = {
  '.id': '내부 ID', '.nextid': '다음 항목 ID', dynamic: '자동 생성', invalid: '오류 상태', bytes: '처리한 데이터', packets: '처리한 패킷',
  running: '동작 중', active: '사용 중', inactive: '비활성', static: '고정', 'immediate-gw': '실제 게이트웨이',
  'actual-interface': '실제 인터페이스', status: '상태', 'last-seen': '마지막 응답', 'expires-after': '임대 남은 시간',
  'active-address': '현재 IP', 'active-mac-address': '현재 MAC', 'active-client-id': '현재 클라이언트 ID', 'active-server': '응답한 서버',
  'host-name': '기기가 알린 이름', 'class-id': '기기 종류 ID', blocked: '차단됨', radius: 'RADIUS', age: '임대 경과',
  rx: '받은 데이터', tx: '보낸 데이터', 'last-handshake': '마지막 연결', 'current-endpoint-address': '현재 접속 주소',
  'current-endpoint-port': '현재 접속 포트', 'debug-info': '디버그 정보', slave: '하위 포트', 'actual-mtu': '실제 MTU',
  'creation-time': '만든 시각', 'rx-byte': '받은 바이트', 'tx-byte': '보낸 바이트', 'rx-packet': '받은 패킷', 'tx-packet': '보낸 패킷',
  'rx-drop': '받다 버린 패킷', 'tx-drop': '보내다 버린 패킷', 'tx-queue-drop': '대기열 초과로 버림', 'rx-error': '수신 오류',
  'tx-error': '송신 오류', 'link-downs': '링크 끊긴 횟수', 'last-link-up-time': '마지막 연결 시각', 'last-link-down-time': '마지막 끊김 시각',
  'default-name': '기본 이름', 'max-l2mtu': '최대 L2 MTU', l2mtu: 'L2 MTU', 'fp-rx-byte': '빠른 경로 수신', 'fp-tx-byte': '빠른 경로 송신',
  'fp-rx-packet': '빠른 경로 수신 패킷', 'fp-tx-packet': '빠른 경로 송신 패킷', 'fp-rps-drop': '빠른 경로 버림',
  'dynamic-servers': '통신사가 준 DNS', 'cache-used': '사용 중인 캐시', 'public-address': '공인 주소', available: '남은 주소', used: '사용 중', total: '전체',
  'dhcp-server': '응답한 DHCP 서버', 'primary-dns': '받은 DNS 1', 'secondary-dns': '받은 DNS 2', builtin: '기본 제공', complete: '응답 확인',
  dhcp: 'DHCP로 등록', published: '대리 응답', 'last-logged-in': '마지막 로그인', expired: '만료', size: '크기', 'last-modified': '수정 시각',
  version: '버전', 'build-time': '빌드 시각', scheduled: '예약된 작업', 'freq-drift': '시계 오차', time: '시각', 'gmt-offset': 'UTC 차이',
  'dst-active': '서머타임', 'loop-protect-status': '루프 감지 상태', 'orig-mac-address': '원래 MAC', ecmp: '다중 경로', connect: '직접 연결', 'local-address': '로컬 주소',
  'discovered-by': '발견 방식', identity: '장비 이름', platform: '플랫폼', 'system-caps': '장비 기능', 'system-caps-enabled': '켜진 기능', unpack: '압축 방식',
  'ipv4-fast-path-active': '빠른 경로 동작', 'ipv4-fasttrack-active': 'FastTrack 동작', 'ipv4-fast-path-bytes': '빠른 경로 바이트',
  'ipv4-fast-path-packets': '빠른 경로 패킷', 'ipv4-fasttrack-bytes': 'FastTrack 바이트', 'ipv4-fasttrack-packets': 'FastTrack 패킷',
  'orig-bytes': '보낸 바이트', 'repl-bytes': '받은 바이트', 'orig-rate': '보내는 속도', 'repl-rate': '받는 속도', 'tcp-state': 'TCP 상태',
  'reply-src-address': '응답 출발지', 'reply-dst-address': '응답 목적지', srcnat: '출발지 변환됨', dstnat: '목적지 변환됨', fasttrack: 'FastTrack',
  assured: '양방향 확인', 'seen-reply': '응답 받음', confirmed: '확정', dying: '종료 중', expected: '예상 연결',
}

export const READONLY_KEYS = new Set([
  ...Object.keys(STATUS_LABELS).filter((k) => k !== 'time'),
  'designated-bridge-id', 'designated-cost', 'designated-port-id', 'discard-transitions', 'forward-transitions', 'forwarding', 'external-fdb-status',
  'edge-port', 'edge-port-discovery', 'hw-offload', 'hw-offload-group', 'learning', 'multicast-router', 'mvrp-applicant-state', 'mvrp-registrar-state',
  'point-to-point-port', 'port-id', 'role', 'rx-bpdu', 'tx-bpdu', 'rx-tc', 'tx-tc', 'sending-rstp', 'topology-changes', 'last-topology-change',
  'root-path-cost', 'actual-path-cost', 'local', 'remote', 'connection', 'switch', 'uptime', 'cpu-load', 'free-memory', 'free-hdd-space',
])

export function isReadonly(key: string) {
  if (READONLY_KEYS.has(key)) return true
  return /^(rx|tx|fp|driver)-/.test(key) && !FIELDS[key]
}

export function fieldDef(key: string): FieldDef {
  if (FIELDS[key]) return FIELDS[key]
  if (STATUS_LABELS[key]) return { label: STATUS_LABELS[key], section: 'status', readonly: true }
  return { label: key.replace(/-/g, ' '), section: 'advanced' }
}

export function sectionOf(key: string): Section {
  if (isReadonly(key)) return 'status'
  return fieldDef(key).section || 'advanced'
}

export const MENUS: MenuDef[] = [
  { group: '인터페이스', path: 'interface', title: '전체 인터페이스', columns: ['name', 'type', 'running', 'mac-address', 'comment'] },
  { group: '인터페이스', path: 'interface/ethernet', title: '유선 포트', columns: ['name', 'default-name', 'running', 'mtu', 'comment'] },
  { group: '인터페이스', path: 'interface/bridge', title: '브리지 (스위치 묶음)', columns: ['name', 'protocol-mode', 'vlan-filtering', 'running', 'comment'], addFields: ['name', 'comment'] },
  { group: '인터페이스', path: 'interface/bridge/port', title: '브리지 소속 포트', columns: ['interface', 'bridge', 'status', 'pvid', 'comment'], addFields: ['interface', 'bridge', 'comment'] },
  { group: '인터페이스', path: 'interface/vlan', title: 'VLAN', columns: ['name', 'vlan-id', 'interface', 'running', 'comment'], addFields: ['name', 'vlan-id', 'interface', 'comment'] },
  { group: '인터페이스', path: 'interface/macvlan', title: '가상 포트 (MACVLAN)', columns: ['name', 'interface', 'mac-address', 'mode', 'running'], addFields: ['name', 'interface', 'comment'] },
  { group: '인터페이스', path: 'interface/list', title: '인터페이스 묶음', columns: ['name', 'include', 'exclude', 'comment'], addFields: ['name', 'comment'] },
  { group: '인터페이스', path: 'interface/list/member', title: '묶음 구성원', columns: ['list', 'interface', 'comment'], addFields: ['list', 'interface', 'comment'] },
  { group: 'VPN', path: 'interface/wireguard', title: 'WireGuard 인터페이스', columns: ['name', 'listen-port', 'running', 'mtu'], addFields: ['name', 'listen-port', 'comment'] },
  { group: 'VPN', path: 'interface/wireguard/peers', title: 'WireGuard 피어', columns: ['name', 'interface', 'allowed-address', 'last-handshake', 'comment'], addFields: ['name', 'interface', 'public-key', 'allowed-address', 'comment'] },
  { group: '주소·경로', path: 'ip/address', title: 'IP 주소', columns: ['address', 'interface', 'network', 'dynamic', 'comment'], addFields: ['address', 'interface', 'comment'] },
  { group: '주소·경로', path: 'ip/route', title: '라우팅 (경로)', columns: ['dst-address', 'gateway', 'distance', 'routing-table', 'active', 'comment'], addFields: ['dst-address', 'gateway', 'distance', 'routing-table', 'comment'] },
  { group: '주소·경로', path: 'routing/table', title: '라우팅 테이블', columns: ['name', 'fib', 'dynamic', 'comment'], addFields: ['name', 'fib', 'comment'] },
  { group: '주소·경로', path: 'routing/rule', title: '라우팅 규칙', columns: ['src-address', 'dst-address', 'table', 'action', 'comment'], addFields: ['src-address', 'dst-address', 'action', 'table', 'comment'] },
  { group: '주소·경로', path: 'ip/arp', title: 'ARP (IP↔MAC 대응표)', columns: ['address', 'mac-address', 'interface', 'status', 'dynamic'], addFields: ['address', 'mac-address', 'interface', 'comment'] },
  { group: '주소·경로', path: 'ip/neighbor', title: '이웃 장비', columns: ['interface', 'mac-address', 'identity', 'platform', 'discovered-by'], readonly: true },
  { group: '주소·경로', path: 'ip/settings', title: 'IP 전역 설정', columns: [] },
  { group: 'DHCP', path: 'ip/dhcp-client', title: 'DHCP 클라이언트 (통신사에서 IP 받기)', columns: ['interface', 'address', 'gateway', 'status', 'comment'], addFields: ['interface', 'add-default-route', 'use-peer-dns', 'comment'] },
  { group: 'DHCP', path: 'ip/dhcp-server', title: 'DHCP 서버', columns: ['name', 'interface', 'address-pool', 'lease-time'], addFields: ['name', 'interface', 'address-pool', 'lease-time'] },
  { group: 'DHCP', path: 'ip/dhcp-server/lease', title: 'DHCP 임대 (IP 배정)', columns: ['comment', 'address', 'mac-address', 'host-name', 'status', 'dynamic'], addFields: ['comment', 'address', 'mac-address', 'server'] },
  { group: 'DHCP', path: 'ip/dhcp-server/network', title: 'DHCP 네트워크 정보', columns: ['address', 'gateway', 'dns-server', 'comment'], addFields: ['address', 'gateway', 'dns-server', 'comment'] },
  { group: 'DHCP', path: 'ip/pool', title: '주소 풀', columns: ['name', 'ranges', 'used', 'available', 'comment'], addFields: ['name', 'ranges', 'comment'] },
  { group: 'DNS', path: 'ip/dns', title: 'DNS 설정', columns: [] },
  { group: 'DNS', path: 'ip/dns/static', title: '내부 도메인 (정적 DNS)', columns: ['name', 'type', 'address', 'ttl', 'comment'], addFields: ['name', 'address', 'ttl', 'comment'] },
  { group: '방화벽', path: 'ip/firewall/filter', title: '허용·차단 규칙', columns: ['comment', 'chain', 'action', 'protocol', 'dst-port', 'in-interface'], addFields: ['comment', 'chain', 'action', 'protocol', 'src-address', 'dst-address', 'dst-port', 'in-interface'] },
  { group: '방화벽', path: 'ip/firewall/nat', title: '주소 변환 (NAT)', columns: ['comment', 'chain', 'action', 'dst-port', 'to-addresses', 'out-interface'], addFields: ['comment', 'chain', 'action', 'protocol', 'dst-port', 'in-interface', 'to-addresses', 'to-ports'] },
  { group: '방화벽', path: 'ip/firewall/mangle', title: '표시 규칙 (Mangle)', columns: ['comment', 'chain', 'action', 'src-address', 'new-connection-mark', 'new-routing-mark'], addFields: ['comment', 'chain', 'action', 'src-address', 'new-connection-mark', 'passthrough'] },
  { group: '방화벽', path: 'ip/firewall/raw', title: '추적 전 규칙 (Raw)', columns: ['comment', 'chain', 'action', 'src-address', 'dst-address'], addFields: ['comment', 'chain', 'action', 'src-address', 'dst-address'] },
  { group: '방화벽', path: 'ip/firewall/address-list', title: '주소 목록', columns: ['list', 'address', 'comment', 'dynamic'], addFields: ['list', 'address', 'comment'] },
  { group: '방화벽', path: 'ip/firewall/connection', title: '현재 연결', columns: ['protocol', 'src-address', 'dst-address', 'tcp-state', 'orig-bytes', 'repl-bytes'], readonly: true, limit: 300 },
  { group: '서비스', path: 'ip/service', title: '관리 서비스', columns: ['name', 'port', 'address', 'disabled'] },
  { group: '서비스', path: 'ip/cloud', title: 'MikroTik 클라우드 (DDNS)', columns: [] },
  { group: '서비스', path: 'ip/upnp', title: 'UPnP', columns: [] },
  { group: '서비스', path: 'tool/netwatch', title: '주소 감시 (Netwatch)', columns: ['host', 'status', 'interval', 'comment'], addFields: ['host', 'interval', 'comment'] },
  { group: '서비스', path: 'queue/simple', title: '속도 제한 (Simple Queue)', columns: ['name', 'target', 'max-limit', 'comment'], addFields: ['name', 'target', 'max-limit', 'comment'] },
  { group: '시스템', path: 'system/identity', title: '장비 이름', columns: [] },
  { group: '시스템', path: 'system/clock', title: '시계·시간대', columns: [] },
  { group: '시스템', path: 'system/ntp/client', title: '시간 동기화 (NTP)', columns: [] },
  { group: '시스템', path: 'system/scheduler', title: '예약 작업', columns: ['name', 'start-time', 'interval', 'comment'], addFields: ['name', 'start-time', 'interval', 'on-event', 'comment'] },
  { group: '시스템', path: 'system/script', title: '스크립트', columns: ['name', 'comment'], addFields: ['name', 'source', 'comment'] },
  { group: '시스템', path: 'system/package', title: '설치된 패키지', columns: ['name', 'version', 'build-time', 'disabled'] },
  { group: '시스템', path: 'user', title: '사용자', columns: ['name', 'group', 'last-logged-in', 'address', 'comment'], addFields: ['name', 'group', 'password', 'comment'] },
  { group: '시스템', path: 'user/group', title: '권한 그룹', columns: ['name', 'policy'], addFields: ['name', 'policy', 'comment'] },
  { group: '시스템', path: 'file', title: '파일', columns: ['name', 'type', 'size', 'last-modified'] },
]

export const menuOf = (path: string): MenuDef =>
  MENUS.find((m) => m.path === path) || { path, title: path, group: '직접 입력', columns: [] }

export function displayValue(key: string, v: string | undefined): string {
  if (v === undefined || v === '') return ''
  const def = FIELDS[key]
  if (def?.kind === 'flags' && def.options) {
    return v.split(',').map((x) => def.options!.find(([val]) => val === x.trim())?.[1] ?? x).join(' · ')
  }
  if (def?.options) {
    const o = def.options.find(([val]) => val === v)
    if (o) return o[1]
  }
  if (v === 'true') return '예'
  if (v === 'false') return '아니오'
  return v
}


export const MENU_HINTS: Record<string, string> = {
  interface: '라우터에 있는 모든 포트와 가상 연결',
  'interface/ethernet': '본체에 달린 실제 랜 포트(ether1~8, SFP)',
  'interface/bridge': '여러 포트를 하나의 스위치처럼 묶은 것. 사무실 내부망이 여기에 묶여 있음',
  'interface/bridge/port': '어떤 포트가 어느 브리지(내부망)에 속하는지',
  'interface/vlan': '한 선으로 여러 네트워크를 나눠 쓰는 가상 포트',
  'interface/macvlan': '한 포트에 MAC을 여러 개 붙여 회선을 여러 개처럼 쓰는 가상 포트. 같은 선에 회선을 여러 개 받을 때 씀',
  'interface/list': '방화벽에서 한꺼번에 가리키려고 만든 인터페이스 이름표(LAN, WAN 등)',
  'interface/list/member': '어떤 인터페이스가 어떤 이름표(LAN/WAN)에 속하는지',
  'interface/wireguard': 'VPN 서버. 외부에서 이 포트로 접속함',
  'interface/wireguard/peers': 'VPN에 접속할 수 있는 사람·서버 목록',
  'ip/address': '각 인터페이스에 붙은 IP 주소',
  'ip/route': '어느 목적지로 가는 패킷을 어느 게이트웨이로 보낼지 정한 길 안내표',
  'routing/table': '경로표 묶음. 회선별 전용 출구 경로가 여기 따로 있음',
  'routing/rule': '조건에 따라 다른 경로표를 쓰게 하는 규칙',
  'ip/arp': 'IP 주소와 기기 MAC 주소의 대응표. 지금 응답하는 기기를 알 수 있음',
  'ip/neighbor': '같은 망에서 자신을 알려 온 네트워크 장비',
  'ip/settings': '라우터 전체의 IP 처리 방식',
  'ip/dhcp-client': '통신사 모뎀에서 공인 IP를 자동으로 받아오는 설정',
  'ip/dhcp-server': '사무실 기기에 내부 IP를 자동으로 나눠주는 서버',
  'ip/dhcp-server/lease': '어떤 기기에 어떤 IP를 줬는지. 고정하면 항상 같은 IP',
  'ip/dhcp-server/network': 'IP를 나눠줄 때 함께 알려주는 게이트웨이·DNS',
  'ip/pool': 'DHCP가 나눠줄 수 있는 IP 범위',
  'ip/dns': '라우터가 쓰는 도메인 주소 조회 서버',
  'ip/dns/static': '내부에서만 쓰는 도메인 이름(예: router.lan)',
  'ip/firewall/filter': '어떤 접속을 허용·차단할지. 위에서부터 차례로 검사함',
  'ip/firewall/nat': '주소를 바꿔주는 규칙. 인터넷 공유와 포트포워딩',
  'ip/firewall/mangle': '패킷에 표시를 붙여 경로를 고르게 하는 규칙. 회선별 출구 지정에 쓰임',
  'ip/firewall/raw': '연결 추적 전에 먼저 걸러내는 규칙. 대량 공격 차단용',
  'ip/firewall/address-list': '방화벽에서 한꺼번에 가리킬 IP 묶음',
  'ip/firewall/connection': '지금 라우터를 지나가고 있는 연결. 검색하지 않으면 300개까지만 표시',
  'ip/service': '라우터에 접속하는 관리 방법(웹, SSH, WinBox 등)',
  'ip/cloud': 'MikroTik이 제공하는 고정 도메인(DDNS)',
  'ip/upnp': '게임기·앱이 포트포워딩을 스스로 여는 기능',
  'tool/netwatch': '특정 주소가 살아있는지 주기적으로 확인',
  'queue/simple': '기기·대역별 속도 제한',
  'system/identity': '라우터 이름',
  'system/clock': '라우터 시계와 시간대',
  'system/ntp/client': '인터넷 시간 서버로 시계 맞추기',
  'system/scheduler': '정해진 시간에 자동 실행할 작업',
  'system/script': '저장해 둔 명령 묶음',
  'system/package': '설치된 RouterOS 구성요소',
  user: '라우터 관리 계정',
  'user/group': '계정에 줄 수 있는 권한 묶음',
  file: '라우터에 저장된 파일(백업 등)',
}

export const FIELD_HINTS: Record<string, string> = {
  disabled: '끄면 지우지 않고 잠시 멈춤',
  comment: '알아보기 쉽게 붙이는 이름표. 동작에는 영향 없음',
  address: 'IP 주소. /24 처럼 대역을 붙이기도 함',
  'mac-address': '기기마다 고유한 하드웨어 주소',
  interface: '적용할 포트',
  'dst-address': '이 주소로 가는 것만 해당. 비우면 전부',
  'src-address': '이 주소에서 오는 것만 해당. 비우면 전부',
  gateway: '패킷을 넘겨줄 다음 장비 주소',
  distance: '같은 목적지 경로가 여러 개면 숫자 작은 것을 먼저 씀',
  'routing-table': '이 경로가 속한 경로표. main이 기본',
  'check-gateway': '게이트웨이가 죽으면 이 경로를 자동으로 빼고 다음 순위로 넘김',
  'lease-time': '기기가 IP를 받은 뒤 다시 요청할 때까지 시간',
  'address-pool': '나눠줄 IP 범위',
  ranges: '예: 192.168.88.10-192.168.88.199',
  'add-default-route': '받아온 게이트웨이를 인터넷 기본 경로로 자동 등록할지',
  'use-peer-dns': '통신사가 알려준 DNS를 라우터가 쓸지',
  servers: '직접 지정할 DNS. 비우면 통신사 DNS 사용',
  'allow-remote-requests': '켜면 사무실 기기가 라우터를 DNS 서버로 쓸 수 있음',
  action: '조건에 맞으면 할 일',
  protocol: '비우면 모든 종류',
  'dst-port': '예: 80, 443, 8000-8100. 프로토콜을 TCP/UDP로 정해야 함',
  'src-port': '보내는 쪽 포트. 보통 비워 둠',
  'in-interface': '이 포트로 들어온 것만. 앞에 ! 를 붙이면 "이 포트가 아닌 것"',
  'out-interface': '이 포트로 나가는 것만',
  'in-interface-list': 'LAN·WAN 같은 묶음 이름. 앞에 ! 를 붙이면 반대',
  'out-interface-list': 'LAN·WAN 같은 묶음 이름',
  'src-address-list': '주소 목록에 들어 있는 곳에서 온 것만',
  'dst-address-list': '주소 목록에 들어 있는 곳으로 가는 것만',
  'connection-state': 'new: 새 연결 · established: 이미 맺은 연결 · related: 관련 연결 · invalid: 잘못된 패킷',
  'connection-nat-state': 'dstnat: 포트포워딩된 연결. !dstnat 은 포트포워딩 안 된 연결',
  'dst-address-type': 'local 이면 라우터 자신의 주소로 오는 것',
  'to-addresses': '포트포워딩이면 받을 내부 기기 IP',
  'to-ports': '내부 기기의 포트. 비우면 원래 포트 그대로',
  'new-connection-mark': '이 연결에 붙일 이름표. 뒤 규칙에서 조건으로 씀',
  'new-routing-mark': '이 이름의 경로표를 쓰게 함',
  passthrough: '끄면 여기서 검사를 멈춤',
  log: '맞을 때마다 로그에 기록',
  'jump-target': '이동해서 검사할 사용자 체인 이름',
  list: '같은 이름끼리 한 묶음이 됨',
  timeout: '지나면 자동으로 지워짐. 비우면 영구',
  'allowed-address': '이 피어가 쓸 VPN 주소. 서버 피어는 뒤쪽 내부망 대역도 넣음',
  'public-key': '상대방 WireGuard 공개키',
  'listen-port': '외부에서 접속할 UDP 포트',
  'endpoint-address': '라우터가 먼저 접속할 상대 주소. 보통 비워 둠',
  'persistent-keepalive': 'NAT 뒤 상대와 연결을 유지하려고 주기적으로 신호를 보냄. 예: 25s',
  mtu: '한 번에 보낼 수 있는 최대 크기. 보통 건드리지 않음',
  arp: 'IP↔MAC 응답 방식. 보통 사용',
  mode: 'bridge 면 같은 포트의 다른 가상 포트끼리 통신 가능',
  'protocol-mode': '케이블 고리(루프)로 망이 마비되는 걸 막는 방식. 보통 RSTP',
  'vlan-filtering': '켜면 VLAN 설정대로만 통과. 잘못 켜면 내부망이 끊김',
  pvid: '태그 없이 들어온 패킷에 붙일 VLAN 번호',
  fib: '켜야 이 경로표가 실제 전달에 쓰임',
  port: '서비스가 기다리는 포트 번호',
  group: 'full: 모든 권한 · write: 설정 변경 · read: 보기만',
  password: '바꾸면 이 화면이 쓰는 계정이면 .env 도 바꿔야 함',
  'time-zone-name': '예: Asia/Seoul',
  enabled: '켜야 동작함',
  'ddns-enabled': '켜면 xxxx.sn.mynetname.net 주소가 생김',
  'ip-forward': '끄면 라우터가 패킷을 전달하지 않아 인터넷이 끊김',
  'rp-filter': '들어온 길이 이상한 패킷을 버림. 다중 회선이면 loose 또는 안 함',
  'tcp-syncookies': 'SYN 폭주 공격을 받을 때 버티게 해 줌',
  'max-limit': '예: 10M/50M (업로드/다운로드)',
  target: '제한할 IP 또는 대역',
  host: '살아있는지 확인할 주소',
  interval: '반복 간격. 예: 1d, 30m',
  'on-event': '실행할 RouterOS 명령 또는 스크립트 이름',
  source: 'RouterOS 명령',
  'start-time': '예: 03:00:00 또는 startup',
  'dns-server': '기기에 알려줄 DNS 주소',
  name: '알아볼 이름',
  ttl: '다른 기기가 이 답을 기억하는 시간',
  'lease-script': 'IP를 줄 때마다 실행할 명령',
  include: '이 묶음에 포함할 다른 묶음',
  exclude: '이 묶음에서 뺄 다른 묶음',
  'auto-negotiation': '연결된 장비와 속도를 자동으로 맞춤',
  vrf: '가상 라우터 구분. 보통 main 그대로',
  'cache-size': '최근 조회 결과를 기억해 둘 크기',
  'cache-max-ttl': '조회 결과를 최대 얼마나 기억할지',
  'use-doh-server': '암호화된 DNS 주소. 예: https://cloudflare-dns.com/dns-query',
  'verify-doh-cert': 'DoH 서버 인증서를 확인. 쓰려면 인증서를 먼저 넣어야 함',
  'mdns-repeat-ifaces': '프린터·에어플레이 같은 기기 찾기 신호를 넘겨줄 포트',
  'address-list-extra-time': 'DNS로 만든 주소 목록 항목을 TTL보다 더 유지할 시간',
  'query-server-timeout': '서버 하나가 응답을 안 할 때 기다릴 시간',
  'query-total-timeout': '조회 하나에 쓸 최대 시간',
  'max-udp-packet-size': '보통 건드리지 않음',
  'time-zone-autodetect': '공인 IP 위치로 시간대를 자동 설정',
  'arp-timeout': 'IP↔MAC 대응을 기억하는 시간',
  'loop-protect': '케이블 고리가 생기면 포트를 잠시 막음',
  'max-sessions': '동시에 접속할 수 있는 수',
  'default-route-tables': '기본 경로를 넣을 경로표',
  'dhcp-options': '통신사에 보낼 정보. 보통 그대로',
  'use-peer-ntp': '통신사가 알려준 시간 서버로 시계를 맞춤',
  'inactivity-timeout': '아무 조작이 없으면 로그아웃할 시간',
}

export function hintOf(key: string): string | undefined {
  return FIELDS[key]?.hint || FIELD_HINTS[key]
}
export function menuHint(path: string): string | undefined {
  return MENU_HINTS[path]
}

const PRIORITY = [
  'name', 'comment', 'disabled', 'list', 'address', 'interface', 'mac-address',
  'chain', 'protocol', 'src-address', 'src-port', 'dst-address', 'dst-port', 'in-interface', 'in-interface-list',
  'out-interface', 'out-interface-list', 'src-address-list', 'dst-address-list', 'connection-state', 'connection-nat-state',
  'dst-address-type', 'connection-mark', 'routing-mark',
  'action', 'to-addresses', 'to-ports', 'jump-target', 'new-connection-mark', 'new-routing-mark', 'new-packet-mark',
  'address-list', 'address-list-timeout', 'passthrough', 'log', 'log-prefix',
]
const FIELD_ORDER = Object.keys(FIELDS)
export function fieldRank(k: string) {
  const p = PRIORITY.indexOf(k)
  if (p >= 0) return p
  const f = FIELD_ORDER.indexOf(k)
  return f >= 0 ? 100 + f : 1000
}

const SHORT: Record<string, Record<string, string>> = {
  chain: { input: '라우터로 들어옴', forward: '거쳐 감', output: '라우터가 보냄', srcnat: '나갈 때 변환', dstnat: '들어올 때 변환', prerouting: '들어온 직후', postrouting: '나가기 직전' },
}
export function shortValue(key: string, v: string): string {
  if (SHORT[key]?.[v]) return SHORT[key][v]
  return displayValue(key, v).replace(/\s*\(.*\)$/, '')
}
const PLAIN = new Set(['comment', 'name', 'list', 'group', 'time-zone-name', 'policy', 'skin'])
export const isPlainText = (k: string) => PLAIN.has(k) || !!FIELDS[k]?.options

const DUR_UNIT: Record<string, string> = { w: '주', d: '일', h: '시간', m: '분', s: '초', ms: '밀리초' }
export function durationKo(v: string): string | null {
  if (!/^(\d+(ms|w|d|h|m|s))+$/.test(v)) return null
  return [...v.matchAll(/(\d+)(ms|w|d|h|m|s)/g)].map(([, n, u]) => `${n}${DUR_UNIT[u]}`).join(' ')
}
