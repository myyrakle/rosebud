import { useQuery } from '@tanstack/react-query'
import { getList, truthy, type Row } from './api'
import { parseDuration } from './format'

export type Tone = 'ok' | 'warn' | 'bad' | 'idle'

export type Wan = {
  name: string
  routeId: string
  distance: number
  disabled: boolean
  active: boolean
  tone: Tone
  status: string
  probe: string
  gateway: string
  ip: string
  vip: string
}

export async function loadWans(): Promise<Wan[]> {
  const [routes, ifaces, addrs, mangle, dhcpc] = await Promise.all([
    getList('ip/route?dst-address=0.0.0.0/0&routing-table=main'),
    getList('interface'),
    getList('ip/address'),
    getList('ip/firewall/mangle'),
    getList('ip/dhcp-client'),
  ])
  const ifByName = Object.fromEntries(ifaces.map((i) => [i.name, i]))
  const vip: Record<string, string> = {}
  for (const m of mangle) {
    const t = (m['new-connection-mark'] || '').match(/^egress-(.+)$/)
    if (m.action === 'mark-connection' && t && m['src-address']) vip[t[1]] = m['src-address']
  }
  const wans: Wan[] = []
  for (const r of routes) {
    const m = (r.comment || '').match(/^failover default (\S+)/)
    if (!m) continue
    const name = m[1]
    const iface = ifByName[name] || ({} as Row)
    const addr = addrs.find((a) => a.interface === name)
    const dc = dhcpc.find((d) => d.interface === name)
    const disabled = truthy(r.disabled)
    const active = truthy(r.active)
    const unreachable = truthy(r.inactive) && !disabled
    const down = !truthy(iface.running) || truthy(iface.disabled)
    let tone: Tone = 'ok'
    let status = '대기'
    if (disabled) [tone, status] = ['idle', '꺼짐']
    else if (down) [tone, status] = ['bad', '링크 끊김']
    else if (unreachable) [tone, status] = ['bad', '응답 없음']
    else if (active) status = '사용 중'
    wans.push({
      name,
      routeId: r['.id'],
      distance: Number(r.distance),
      disabled,
      active,
      tone,
      status,
      probe: r.gateway,
      gateway: (r['immediate-gw'] || '').split('%')[0] || dc?.gateway || '',
      ip: (addr?.address || dc?.address || '').split('/')[0],
      vip: vip[name] || '',
    })
  }
  return wans.sort((a, b) => a.distance - b.distance)
}

export const useWans = (refetchInterval?: number) => useQuery({ queryKey: ['wans'], queryFn: loadWans, refetchInterval })

export function peerOnline(p: Row) {
  const s = parseDuration(p['last-handshake'])
  return s != null && s < 180 && !truthy(p.disabled)
}

export const wgIp = (p: Row) => (p['allowed-address'] || '').split(',')[0].split('/')[0]
export const peerName = (p: Row) => p.name || p.comment || wgIp(p)

// ---------- rule sentences ----------
const SKIP = new Set([
  '.id', 'chain', 'action', 'comment', 'disabled', 'dynamic', 'invalid', 'bytes', 'packets', 'log', 'log-prefix',
  'to-addresses', 'to-ports', 'place-before', 'passthrough', '_table',
])
const neg = (v: string): [boolean, string] => (v.startsWith('!') ? [true, v.slice(1)] : [false, v])

const PHRASES: Record<string, (v: string) => string> = {
  protocol: (v) => v.toUpperCase(),
  'dst-port': (v) => `포트 ${v}`,
  'src-port': (v) => `출발 포트 ${v}`,
  'src-address': (v) => { const [n, x] = neg(v); return n ? `출발지 ${x} 제외` : `${x}에서` },
  'dst-address': (v) => { const [n, x] = neg(v); return n ? `목적지 ${x} 제외` : `${x}(으)로` },
  'src-address-list': (v) => { const [n, x] = neg(v); return n ? `[${x}] 목록 외 출발` : `[${x}] 목록에서` },
  'dst-address-list': (v) => { const [n, x] = neg(v); return n ? `[${x}] 목록 외 목적지` : `[${x}] 목록으로` },
  'in-interface': (v) => { const [n, x] = neg(v); return n ? `${x} 말고 다른 곳으로 들어옴` : `${x}로 들어옴` },
  'out-interface': (v) => { const [n, x] = neg(v); return n ? `${x} 말고 다른 곳으로 나감` : `${x}로 나감` },
  'in-interface-list': (v) => { const [n, x] = neg(v); return n ? `${x} 쪽이 아닌 곳에서 들어옴` : `${x} 쪽에서 들어옴` },
  'out-interface-list': (v) => { const [n, x] = neg(v); return n ? `${x} 쪽이 아닌 곳으로 나감` : `${x} 쪽으로 나감` },
  'connection-state': (v) => v.split(',').map((x) => ({ new: '새 연결', established: '이미 맺은 연결', related: '관련 연결', untracked: '추적 안 함', invalid: '잘못된 패킷' } as Record<string, string>)[x.trim()] || x).join('·'),
  'connection-nat-state': (v) => { const [n, x] = neg(v); return x === 'dstnat' ? (n ? '포트포워딩 안 된 연결' : '포트포워딩된 연결') : `${x}${n ? ' 아님' : ''}` },
  'dst-address-type': (v) => (v === 'local' ? '라우터 자신에게 옴' : `목적지 유형 ${v}`),
  'ipsec-policy': (v) => ({ 'in,ipsec': 'IPsec 터널로 들어온 것', 'out,ipsec': 'IPsec 터널로 나갈 것', 'out,none': 'IPsec 터널이 아닌 것', 'in,none': 'IPsec 터널이 아닌 것' } as Record<string, string>)[v] || `IPsec ${v}`,
}

export const ACTIONS: Record<string, [string, Tone]> = {
  accept: ['허용', 'ok'],
  drop: ['차단', 'bad'],
  reject: ['거부', 'bad'],
  masquerade: ['공인 IP로 변환', 'idle'],
  'dst-nat': ['전달', 'idle'],
  'src-nat': ['출발지 변환', 'idle'],
  fasttrack: ['빠른 경로', 'idle'],
  'fasttrack-connection': ['빠른 경로', 'idle'],
  'mark-connection': ['연결 표시', 'idle'],
  'mark-routing': ['경로 표시', 'idle'],
  'add-src-to-address-list': ['출발지 목록 추가', 'idle'],
  log: ['기록', 'idle'],
  jump: ['이동', 'idle'],
  return: ['복귀', 'idle'],
  passthrough: ['통과', 'idle'],
}

export function ruleConditions(r: Row): string[] {
  const parts: string[] = []
  for (const [k, v] of Object.entries(r)) {
    if (SKIP.has(k) || v === '' || v == null) continue
    if (PHRASES[k]) parts.push(PHRASES[k](v))
    else if (!/^(new-|jump-target|address-list)/.test(k)) parts.push(`${k}=${v}`)
  }
  return parts
}

export function ruleTarget(r: Row): string {
  if (r.action === 'dst-nat') return `${r['to-addresses'] || ''}${r['to-ports'] ? ':' + r['to-ports'] : ''}`
  return r['new-routing-mark'] || r['new-connection-mark'] || r['jump-target'] || ''
}
