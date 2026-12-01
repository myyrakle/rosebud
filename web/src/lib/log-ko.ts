const VIA: Record<string, string> = { web: '웹', ssh: 'SSH', api: 'API', 'rest-api': 'REST API', winbox: 'WinBox', telnet: 'Telnet', ftp: 'FTP' }
const via = (v: string) => VIA[v] || v
const ro = (word: string) => {
  const c = word.charCodeAt(word.length - 1)
  if (c < 0xac00 || c > 0xd7a3) return `${word}로`
  const jong = (c - 0xac00) % 28
  return jong === 0 || jong === 8 ? `${word}로` : `${word}으로`
}

const OBJ: Record<string, string> = {
  'address list entry': '주소 목록 항목', 'dhcp lease': 'DHCP 임대', 'filter rule': '방화벽 규칙', 'nat rule': 'NAT 규칙',
  'mangle rule': '표시 규칙', route: '경로', 'ip address': 'IP 주소', 'interface': '인터페이스', 'wireguard peer': 'VPN 피어',
  'user': '사용자', 'service': '관리 서비스', 'dns': 'DNS', 'item': '항목', 'static dns entry': '내부 도메인',
}
const obj = (w: string) => OBJ[w.toLowerCase()] || w

const RULES: [RegExp, (...m: string[]) => string][] = [
  [/^login failure for user (\S+) from (\S+) via (\S+)/, (u, ip, v) => `로그인 실패 — ${u}, ${ip}에서 ${ro(via(v))} 시도`],
  [/^user (\S+) logged in from (\S+) via (\S+)/, (u, ip, v) => `${u} 로그인 — ${ip}, ${via(v)}`],
  [/^user (\S+) logged in via (\S+)/, (u, v) => `${u} 로그인 — ${via(v)}`],
  [/^user (\S+) logged out from (\S+) via (\S+)/, (u, ip, v) => `${u} 로그아웃 — ${ip}, ${via(v)}`],
  [/^user (\S+) logged out via (\S+)/, (u, v) => `${u} 로그아웃 — ${via(v)}`],
  [/^(\S+) assigned (\S+) for (\S+)\s*(.*)$/, (_s, ip, mac, host) => `IP 배정 — ${host || mac}에 ${ip}`],
  [/^(\S+) deassigned (\S+) for (\S+)\s*(.*)$/, (_s, ip, mac, host) => `IP 반납 — ${host || mac}가 ${ip} 반납`],
  [/^possible SYN flooding on tcp port (\d+)/, (p) => `SYN 폭주 공격 의심 — TCP ${p}번 포트`],
  [/^cache full, not storing/, () => 'DNS 캐시가 가득 차 새 결과를 저장하지 못함'],
  [/^(\S+) link up/, (i) => `${i} 연결됨`],
  [/^(\S+) link down/, (i) => `${i} 끊김`],
  [/^executing script from (\S+) failed/, (f) => `${f}에서 보낸 스크립트 실행 실패`],
  [/bad command name (\S+)/, (c) => `알 수 없는 명령 "${c}"`],
  [/^(.+) (added|changed|removed) by (\S+?)(?::|$)/, (what, act, by) => `${obj(what)} ${({ added: '추가', changed: '변경', removed: '삭제' } as Record<string, string>)[act]} — ${by.includes('api') ? 'API로' : `${via(by.replace(/@.*/, '').replace(/^.*\//, ''))}에서`}`],
  [/^router rebooted/, () => '라우터 재부팅됨'],
  [/^cloud change time (.+) => (.+)$/, (from, to) => `인터넷 시간으로 시계 맞춤 — ${from} → ${to}`],
]

export function translateLog(msg: string): string | null {
  for (const [re, fn] of RULES) {
    const m = msg.match(re)
    if (m) return fn(...m.slice(1))
  }
  return null
}
