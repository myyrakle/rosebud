import { useMemo, useState } from 'react'
import { useSearchParams } from 'react-router'
import { MoreHorizontal, Plus } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator, DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table'
import { Empty, ErrorCard, Loading, PageHeader, ToneBadge } from '@/components/common'
import { DeviceIcon, FilterChip } from '@/components/visual'
import { KIND_META, guessKind, type DeviceKind } from '@/lib/device-kind'
import { Ban, Pin, Rows3, Wifi } from 'lucide-react'
import { useDialogs } from '@/components/dialogs'
import { command, del, getList, patch, put, truthy, type Row } from '@/lib/api'
import { useList } from '@/lib/query'
import { ago, bytes, ipNum } from '@/lib/format'
import { BarList, SERIES, SegmentBar } from '@/components/charts'

const BLOCK_LIST = 'ui-blocked'
const BLOCK_COMMENT = 'ui: 차단된 기기'

type Device = {
  id: string | null
  name: string
  host: string
  ip: string
  mac: string
  fixed: boolean
  manual: boolean
  online: boolean
  lastSeen: string
  kind: DeviceKind
  disabled: boolean
  blocked?: Row
}

async function ensureBlockRule() {
  const rules = await getList('ip/firewall/filter')
  if (rules.some((r) => r.comment === BLOCK_COMMENT)) return
  const firstForward = rules.find((r) => r.chain === 'forward' && !truthy(r.dynamic))
  const body: Record<string, string> = { chain: 'forward', action: 'drop', 'src-address-list': BLOCK_LIST, comment: BLOCK_COMMENT }
  if (firstForward) body['place-before'] = firstForward['.id']
  await put('ip/firewall/filter', body, '차단 규칙 생성', { quiet: true })
}

export default function Devices() {
  const leases = useList('ip/dhcp-server/lease', { refetchInterval: 15000 })
  const arp = useList('ip/arp', { refetchInterval: 15000 })
  const blockedList = useList(`ip/firewall/address-list?list=${BLOCK_LIST}`)
  const servers = useList('ip/dhcp-server')
  const conns = useList('ip/firewall/connection', { refetchInterval: 15000 })
  const [params, setParams] = useSearchParams()
  const filter = params.get('f') || 'all'
  const [q, setQ] = useState('')
  const { confirm, form } = useDialogs()

  const devices = useMemo<Device[]>(() => {
    if (!leases.data || !arp.data) return []
    const arpByMac = Object.fromEntries(arp.data.filter((a) => a['mac-address']).map((a) => [a['mac-address'], a]))
    const blocked = Object.fromEntries((blockedList.data ?? []).map((a) => [a.address, a]))
    const list: Device[] = leases.data.map((l) => {
      const a = arpByMac[l['mac-address']]
      const ip = l['active-address'] || l.address
      return {
        id: l['.id'], name: l.comment || '', host: l['host-name'] || '', ip, mac: l['mac-address'],
        fixed: !truthy(l.dynamic), manual: false, online: l.status === 'bound' && (!a || truthy(a.complete)),
        kind: guessKind(l.comment, l['host-name'], l['class-id']),
        lastSeen: l['last-seen'] || '', disabled: truthy(l.disabled), blocked: blocked[ip],
      }
    })
    const seen = new Set(leases.data.map((l) => l['mac-address']))
    for (const a of arp.data) {
      if (a.interface !== 'bridge' || !a['mac-address'] || seen.has(a['mac-address']) || !truthy(a.complete)) continue
      list.push({ id: null, kind: guessKind(a.comment), name: a.comment || '', host: '', ip: a.address, mac: a['mac-address'], fixed: false, manual: true, online: true, lastSeen: '', disabled: false, blocked: blocked[a.address] })
    }
    return list.sort((x, y) => Number(y.online) - Number(x.online) || ipNum(x.ip) - ipNum(y.ip))
  }, [leases.data, arp.data, blockedList.data])

  if (leases.isError) return <ErrorCard error={leases.error} />
  if (!leases.data || !arp.data) return <Loading />

  const counts: Record<string, number> = {
    all: devices.length,
    online: devices.filter((d) => d.online).length,
    fixed: devices.filter((d) => d.fixed).length,
    blocked: devices.filter((d) => d.blocked).length,
  }
  const rows = devices.filter((d) => {
    if (filter === 'online' && !d.online) return false
    if (filter === 'fixed' && !d.fixed) return false
    if (filter === 'blocked' && !d.blocked) return false
    return !q || `${d.name} ${d.host} ${d.ip} ${d.mac}`.toLowerCase().includes(q.toLowerCase())
  })

  const label = (d: Device) => d.name || d.host || d.ip

  const ensureStatic = async (d: Device) => {
    if (d.fixed) return d.id!
    await command('ip/dhcp-server/lease/make-static', { '.id': d.id })
    const fresh = await getList(`ip/dhcp-server/lease?mac-address=${encodeURIComponent(d.mac)}`)
    return (fresh.find((l) => !truthy(l.dynamic)) || fresh[0])['.id']
  }

  const rename = async (d: Device) => {
    const v = await form({ title: `${label(d)} 이름 바꾸기`, description: `${d.ip} · ${d.mac}`, fields: [{ name: 'name', label: '이름', value: d.name || d.host }] })
    if (!v) return
    const id = await ensureStatic(d)
    await patch(`ip/dhcp-server/lease/${id}`, { comment: v.name }, `${label(d)} 이름 변경`)
  }
  const fix = async (d: Device) => {
    const v = await form({ title: `${label(d)} 고정 IP`, description: `MAC ${d.mac} · 지금 ${d.ip}`, okLabel: '고정', fields: [{ name: 'address', label: '항상 받을 IP 주소', value: d.ip, mono: true }] })
    if (!v) return
    const id = await ensureStatic(d)
    await patch(`ip/dhcp-server/lease/${id}`, { address: v.address, comment: d.name || d.host }, `${label(d)} IP ${v.address} 고정`)
  }
  const toggleBlock = async (d: Device) => {
    if (d.blocked) return del(`ip/firewall/address-list/${d.blocked['.id']}`, `${label(d)} 차단 해제`)
    const ok = await confirm({ title: `${label(d)} 인터넷 차단`, message: `${d.ip}에서 나가는 새 연결을 모두 막습니다.`, okLabel: '차단', danger: true })
    if (!ok) return
    await ensureBlockRule()
    await put('ip/firewall/address-list', { list: BLOCK_LIST, address: d.ip, comment: label(d) }, `${label(d)} 차단`)
  }
  const remove = async (d: Device) => {
    const ok = await confirm({ title: `${label(d)} 임대 삭제`, message: '고정 IP 예약과 이름이 함께 지워집니다.', okLabel: '삭제', danger: true })
    if (ok) await del(`ip/dhcp-server/lease/${d.id}`, `${label(d)} 임대 삭제`)
  }
  const add = async () => {
    const candidates = devices.filter((d) => !d.fixed && d.mac)
    const srv = servers.data ?? []
    const v = await form({
      title: '고정 IP 예약',
      description: '기기가 항상 같은 IP를 받게 합니다',
      okLabel: '예약',
      fields: [
        { name: 'mac', label: 'MAC 주소', placeholder: 'AA:BB:CC:DD:EE:FF', mono: true, required: true, suggestions: candidates.map((d) => ({ value: d.mac, label: `${d.name || d.host || '이름 없음'} · 지금 ${d.ip}`, fill: { address: d.ip, comment: d.name || d.host } })) },
        [{ name: 'address', label: '줄 IP 주소', placeholder: '192.168.88.50', mono: true, required: true }, { name: 'comment', label: '이름' }],
        ...(srv.length > 1 ? [{ name: 'server', label: 'DHCP 서버', type: 'select' as const, options: srv.map((x) => ({ value: x.name, label: x.name })), value: srv[0]?.name }] : []),
      ],
    })
    if (!v) return
    const mac = String(v.mac).toUpperCase()
    const known = devices.find((d) => d.mac === mac)
    await put('ip/dhcp-server/lease', { 'mac-address': mac, address: v.address, comment: v.comment || known?.host || '', server: v.server || srv[0]?.name }, `${v.comment || v.address} 고정 IP 예약`)
  }

  return (
    <>
      <PageHeader title="기기" meta={<Badge variant="secondary">{counts.online}대 접속 중</Badge>} description="사무실 내부망에 붙은 기기입니다. 고정하면 기기가 항상 같은 IP를 받고, 차단하면 그 기기의 인터넷 연결을 막습니다.">
        <Button onClick={add}><Plus />고정 IP 예약</Button>
      </PageHeader>
      <DeviceInsights devices={devices} conns={conns.data ?? []} />
      <div className="mb-3 flex flex-wrap items-center gap-2">
        <Input className="w-64" placeholder="이름, IP, MAC 검색" value={q} onChange={(e) => setQ(e.target.value)} />
        {([['all', '전체', Rows3], ['online', '접속 중', Wifi], ['fixed', '고정 IP', Pin], ['blocked', '차단됨', Ban]] as const).map(([k, l, icon]) => (
          <FilterChip key={k} on={filter === k} icon={icon} count={counts[k]} onClick={() => setParams(k === 'all' ? {} : { f: k })}>{l}</FilterChip>
        ))}
      </div>
      <Card className="py-0">
        <Table>
          <TableHeader>
            <TableRow>
              <TableHead className="w-12" />
              <TableHead>이름</TableHead>
              <TableHead>IP</TableHead>
              <TableHead>MAC</TableHead>
              <TableHead>IP 할당</TableHead>
              <TableHead>마지막 응답</TableHead>
              <TableHead className="w-10" />
            </TableRow>
          </TableHeader>
          <TableBody>
            {rows.map((d) => (
              <TableRow key={d.mac + d.ip} className={d.disabled ? 'opacity-50' : undefined}>
                <TableCell><DeviceIcon kind={d.kind} online={d.online} blocked={!!d.blocked} /></TableCell>
                <TableCell>
                  {d.id ? (
                    <button className="text-left font-medium hover:underline" onClick={() => rename(d)}>
                      {d.name || d.host || <span className="text-muted-foreground">이름 없음</span>}
                    </button>
                  ) : (
                    <div className="font-medium">{d.name || <span className="text-muted-foreground">이름 없음</span>}</div>
                  )}
                  <div className="text-xs text-muted-foreground">{KIND_META[d.kind].label}{d.name && d.host ? ` · ${d.host}` : ''}</div>
                </TableCell>
                <TableCell className="font-mono text-xs">{d.ip}</TableCell>
                <TableCell className="font-mono text-xs text-muted-foreground">{d.mac}</TableCell>
                <TableCell className="space-x-1">
                  {d.manual ? <span className="text-muted-foreground">기기에서 직접 설정</span> : d.fixed ? <Badge variant="outline">고정</Badge> : <span className="text-muted-foreground">자동</span>}
                  {d.blocked && <ToneBadge tone="bad">차단</ToneBadge>}
                </TableCell>
                <TableCell className="text-muted-foreground">{d.lastSeen ? ago(d.lastSeen) : d.online ? '지금' : '—'}</TableCell>
                <TableCell className="text-right">
                  <DropdownMenu>
                    <DropdownMenuTrigger render={<Button variant="ghost" size="icon-sm" aria-label="더보기" />}><MoreHorizontal /></DropdownMenuTrigger>
                    <DropdownMenuContent align="end" className="w-40">
                      {d.id && <DropdownMenuItem onClick={() => rename(d)}>이름 바꾸기</DropdownMenuItem>}
                      {d.id && <DropdownMenuItem onClick={() => fix(d)}>{d.fixed ? 'IP 변경' : 'IP 고정'}</DropdownMenuItem>}
                      <DropdownMenuItem variant={d.blocked ? 'default' : 'destructive'} onClick={() => toggleBlock(d)}>{d.blocked ? '차단 해제' : '인터넷 차단'}</DropdownMenuItem>
                      {d.id && (
                        <>
                          <DropdownMenuSeparator />
                          <DropdownMenuItem variant="destructive" onClick={() => remove(d)}>임대 삭제</DropdownMenuItem>
                        </>
                      )}
                    </DropdownMenuContent>
                  </DropdownMenu>
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
        {!rows.length && <Empty>해당하는 기기 없음</Empty>}
      </Card>
    </>
  )
}

function DeviceInsights({ devices, conns }: { devices: Device[]; conns: Row[] }) {
  const kinds = new Map<DeviceKind, number>()
  for (const d of devices) kinds.set(d.kind, (kinds.get(d.kind) ?? 0) + 1)
  const sorted = [...kinds.entries()].sort((a, b) => b[1] - a[1])
  const top = sorted.slice(0, 5).map(([k, n], i) => ({ label: KIND_META[k].label, value: n, color: SERIES[i], kind: k }))
  const rest = sorted.slice(5).reduce((n, [, v]) => n + v, 0)
  const parts = rest ? [...top, { label: '기타', value: rest, color: 'var(--chart-neutral)', kind: 'unknown' as DeviceKind }] : top

  const byIp = new Map<string, { n: number; bytes: number }>()
  for (const c of conns) {
    const ip = (c['src-address'] || '').split(':')[0]
    if (!ip.startsWith('192.168.')) continue
    const cur = byIp.get(ip) ?? { n: 0, bytes: 0 }
    cur.n++
    cur.bytes += Number(c['orig-bytes'] || 0) + Number(c['repl-bytes'] || 0)
    byIp.set(ip, cur)
  }
  const usage = [...byIp.entries()].sort((a, b) => b[1].bytes - a[1].bytes).slice(0, 6).map(([ip, u]) => {
    const d = devices.find((x) => x.ip === ip)
    const self = ip.endsWith('.1')
    return {
      key: ip,
      lead: d ? <DeviceIcon kind={d.kind} online={d.online} size="sm" /> : self ? <DeviceIcon kind="network" online size="sm" /> : undefined,
      label: d ? d.name || d.host || ip : self ? '라우터' : ip,
      sub: `${ip} · 연결 ${u.n}개`,
      values: [u.bytes],
    }
  })

  return (
    <div className="mb-5 grid grid-cols-1 gap-4 lg:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]">
      <Card className="gap-4 px-5">
        <div className="flex items-baseline justify-between">
          <h2 className="font-bold">기기 종류</h2>
          <span className="text-[13px] text-muted-foreground tabular-nums">{devices.length}대</span>
        </div>
        <SegmentBar parts={parts} />
        <div className="grid grid-cols-2 gap-x-4 gap-y-2">
          {parts.map((p) => {
            const Icon = KIND_META[p.kind].icon
            return (
              <div key={p.label} className="flex items-center gap-2 text-[13px]">
                <span className="size-2.5 shrink-0 rounded-[3px]" style={{ background: p.color }} />
                <Icon className="size-3.5 text-muted-foreground" />
                <span className="truncate">{p.label}</span>
                <span className="ml-auto font-semibold tabular-nums">{p.value}</span>
              </div>
            )
          })}
        </div>
      </Card>
      <Card className="gap-2 px-5">
        <div className="flex items-baseline justify-between">
          <h2 className="font-bold">데이터 사용 상위</h2>
          <span className="text-xs text-muted-foreground">지금 열려 있는 연결 기준</span>
        </div>
        <BarList items={usage} series={[{ label: '주고받은 데이터', color: SERIES[0] }]} format={(v) => bytes(v)} empty="연결 정보를 불러오는 중" />
      </Card>
    </div>
  )
}
