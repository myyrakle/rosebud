import { useMemo, useState } from 'react'
import { Link, useSearchParams } from 'react-router'
import { useQuery } from '@tanstack/react-query'
import {
  Activity, ArrowLeftRight, BookMarked, Boxes, Cable, CalendarClock, ChevronRight, Clock, Cloud, Combine, Download, EthernetPort, FileArchive,
  FileCode2, Gauge, GitBranch, Globe, KeyRound, Layers, ListChecks, ListTree, MapPin, Monitor, Network, Package, Plug, Plus, Radar, Route,
  Search, Server, Settings2, Shield, ShieldAlert, ShieldCheck, Shuffle, SlidersHorizontal, TableProperties, Tag, Timer, Trash2, Upload, User,
  Users, Waypoints, Wrench, type LucideIcon,
} from 'lucide-react'
import { IconTile } from '@/components/visual'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { ScrollArea } from '@/components/ui/scroll-area'
import { Sheet, SheetContent, SheetDescription, SheetFooter, SheetHeader, SheetTitle } from '@/components/ui/sheet'
import { Switch } from '@/components/ui/switch'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table'
import { Dot, Empty, ErrorCard, Loading, ToneBadge } from '@/components/common'
import { useDialogs } from '@/components/dialogs'
import {
  AddFieldPicker, FieldButtons, FieldControl, FieldRow, SectionedFields, candidateKeys, useFieldContext, type FieldContext,
} from '@/components/field-editor'
import { del, get, patch, post, put, truthy, type Row } from '@/lib/api'
import { useList } from '@/lib/query'
import { MENUS, displayValue, fieldDef, isPlainText, isReadonly, menuHint, menuOf, shortValue } from '@/lib/schema'
import { ago, bytes } from '@/lib/format'
import { cn } from '@/lib/utils'

const nameOf = (r: Row) => r.comment || r.name || r.address || r['.id']

const ADDR_KEYS = new Set(['src-address', 'dst-address', 'address', 'to-addresses', 'reply-src-address', 'reply-dst-address', 'active-address'])

function useIpNames() {
  const leases = useList('ip/dhcp-server/lease')
  const peers = useList('interface/wireguard/peers')
  return useMemo(() => {
    const m: Record<string, string> = {}
    for (const l of leases.data ?? []) { const n = l.comment || l['host-name']; if (n) m[l['active-address'] || l.address] = n }
    for (const p of peers.data ?? []) { const n = p.name || p.comment; if (n) m[(p['allowed-address'] || '').split('/')[0]] = n }
    return m
  }, [leases.data, peers.data])
}

function Cell({ k, v, names }: { k: string; v?: string; names: Record<string, string> }) {
  if (v === undefined || v === '') return <span className="text-muted-foreground/50">—</span>
  if (ADDR_KEYS.has(k)) {
    const ip = v.split(':')[0].split('/')[0]
    return <span className="font-mono text-xs">{v}{names[ip] && <span className="ml-1.5 font-sans text-muted-foreground">{names[ip]}</span>}</span>
  }
  if (k === 'running' || k === 'active') return <span className="flex items-center gap-1.5"><Dot tone={truthy(v) ? 'ok' : 'idle'} />{truthy(v) ? '예' : '아니오'}</span>
  if (k === 'dynamic') return truthy(v) ? <ToneBadge>자동</ToneBadge> : <span className="text-muted-foreground">직접</span>
  if (/bytes$/.test(k) || k === 'rx' || k === 'tx' || k === 'size') return <span className="tabular-nums">{bytes(v)}</span>
  if (k === 'last-handshake') return <>{ago(v)}</>
  if (k === 'comment' || k === 'name') return <span className="font-medium">{v}</span>
  if (isPlainText(k)) return <>{shortValue(k, v)}</>
  return <span className="font-mono text-xs">{displayValue(k, v)}</span>
}

function RecordSheet({ path, record, sample, onClose, ctx }: { path: string; record: Row | null; sample: string[]; onClose: () => void; ctx: FieldContext }) {
  const menu = menuOf(path)
  const isNew = record === null
  const original: Record<string, string> = useMemo(() => {
    if (record) return record
    return Object.fromEntries((menu.addFields ?? sample.filter((k) => !isReadonly(k)).slice(0, 8)).map((k) => [k, '']))
  }, [record, menu, sample])
  const [values, setValues] = useState<Record<string, string>>(() => ({ ...original }))
  const [added, setAdded] = useState<string[]>([])
  const { confirm } = useDialogs()
  const dyn = !!record && truthy(record.dynamic)
  const ro = dyn || !!menu.readonly

  const editable = Object.keys(values).filter((k) => !isReadonly(k))
  const status = record ? Object.entries(record).filter(([k]) => isReadonly(k)) : []
  const diff = Object.fromEntries(editable.filter((k) => (values[k] ?? '') !== (original[k] ?? '')).map((k) => [k, values[k]]))
  const dirty = Object.keys(diff).length
  const title = isNew ? `${menu.title} 추가` : nameOf(record!)

  const save = async () => {
    if (isNew) {
      const body = Object.fromEntries(Object.entries(values).filter(([k, v]) => v !== '' && !isReadonly(k)))
      await put(path, body, `${menu.title} 추가`)
    } else if (dirty) {
      await patch(`${path}/${record!['.id']}`, diff, `${menu.title} · ${nameOf(record!)} 변경`)
    }
    onClose()
  }
  const remove = async () => {
    const ok = await confirm({ title: `${nameOf(record!)} 삭제`, message: `${menu.title}에서 이 항목을 지웁니다. 변경 기록에서 되돌릴 수 있습니다.`, okLabel: '삭제', danger: true })
    if (!ok) return
    await del(`${path}/${record!['.id']}`, `${menu.title} · ${nameOf(record!)} 삭제`)
    onClose()
  }

  return (
    <Sheet open onOpenChange={(o) => !o && onClose()}>
      <SheetContent className="w-full gap-0 p-0 data-[side=right]:sm:max-w-2xl">
        <SheetHeader className="border-b p-5">
          <SheetTitle className="flex flex-wrap items-center gap-2 pr-8">
            {title}
            {dyn && <ToneBadge>자동 생성 · 수정 불가</ToneBadge>}
            {record && truthy(record.disabled) && <ToneBadge tone="warn">사용 안 함</ToneBadge>}
          </SheetTitle>
          <SheetDescription>{menu.title} <span className="font-mono text-xs">{path}</span></SheetDescription>
        </SheetHeader>
        <ScrollArea className="min-h-0 flex-1">
          <div className="p-3">
            {ro ? (
              <div className="grid gap-0.5">
                {Object.entries(record ?? {}).map(([k, v]) => (
                  <FieldRow key={k} k={k}><div className="break-all py-1.5 font-mono text-xs">{displayValue(k, v) || '—'}</div></FieldRow>
                ))}
              </div>
            ) : (
              <SectionedFields
                keys={editable}
                status={status}
                extra={
                  <div className="px-2">
                    <AddFieldPicker
                      candidates={candidateKeys(path, Object.keys(values), sample)}
                      onAdd={(k) => {
                        setValues((s) => ({ ...s, [k]: '' }))
                        setAdded((a) => [...a, k])
                      }}
                    />
                  </div>
                }
                render={(k) => (
                  <FieldRow
                    key={k}
                    k={k}
                    changed={!isNew && (values[k] ?? '') !== (original[k] ?? '')}
                    onRemove={added.includes(k) || (isNew && !menu.addFields?.includes(k)) ? () => {
                      setValues((s) => { const n = { ...s }; delete n[k]; return n })
                      setAdded((a) => a.filter((x) => x !== k))
                    } : undefined}
                  >
                    <FieldControl id={`fe_${k}`} k={k} value={values[k] ?? ''} original={original[k]} ctx={ctx} onChange={(v) => setValues((s) => ({ ...s, [k]: v }))} />
                  </FieldRow>
                )}
              />
            )}
          </div>
        </ScrollArea>
        <SheetFooter className="flex-row items-center border-t p-4">
          {record && !ro ? <Button variant="ghost" className="text-destructive" onClick={remove}><Trash2 />삭제</Button> : <span />}
          <div className="flex-1" />
          {ro ? <Button variant="outline" onClick={onClose}>닫기</Button> : (
            <FieldButtons dirty={isNew ? 0 : dirty} onReset={() => { setValues({ ...original }); setAdded([]) }}>
              <Button variant="outline" onClick={onClose}>취소</Button>
              <Button disabled={!isNew && !dirty} onClick={save}>{isNew ? '추가' : '저장'}</Button>
            </FieldButtons>
          )}
        </SheetFooter>
      </SheetContent>
    </Sheet>
  )
}

function SingleForm({ path, data, ctx }: { path: string; data: Record<string, string>; ctx: FieldContext }) {
  const [values, setValues] = useState<Record<string, string>>({ ...data })
  const editable = Object.keys(data).filter((k) => !isReadonly(k))
  const status = Object.entries(data).filter(([k]) => isReadonly(k))
  const diff = Object.fromEntries(editable.filter((k) => values[k] !== data[k]).map((k) => [k, values[k]]))
  const dirty = Object.keys(diff).length
  return (
    <Card className="gap-0 py-0">
      <CardContent className="p-3">
        <SectionedFields
          keys={editable}
          status={status}
          render={(k) => (
            <FieldRow key={k} k={k} changed={values[k] !== data[k]}>
              <FieldControl id={`fe_${k}`} k={k} value={values[k] ?? ''} original={data[k]} ctx={ctx} onChange={(v) => setValues((s) => ({ ...s, [k]: v }))} />
            </FieldRow>
          )}
        />
      </CardContent>
      <div className="sticky bottom-0 flex items-center justify-end gap-2 rounded-b-xl border-t bg-card/95 p-3 backdrop-blur">
        <FieldButtons dirty={dirty} onReset={() => setValues({ ...data })}>
          <Button disabled={!dirty} onClick={() => post(`${path}/set`, diff, `${menuOf(path).title} 변경`)}>저장</Button>
        </FieldButtons>
      </div>
    </Card>
  )
}

const GROUP_ICON: Record<string, LucideIcon> = {
  인터페이스: Cable, VPN: Waypoints, '주소·경로': Route, DHCP: Network, DNS: Globe, 방화벽: Shield, 서비스: Server, 시스템: Settings2,
}
const MENU_ICON: Record<string, LucideIcon> = {
  interface: Cable, 'interface/ethernet': EthernetPort, 'interface/bridge': Combine, 'interface/bridge/port': Combine, 'interface/vlan': Layers,
  'interface/macvlan': Layers, 'interface/list': ListTree, 'interface/list/member': ListTree, 'interface/wireguard': Waypoints,
  'interface/wireguard/peers': Users, 'ip/address': MapPin, 'ip/route': Route, 'routing/table': TableProperties, 'routing/rule': GitBranch,
  'ip/arp': ArrowLeftRight, 'ip/neighbor': Radar, 'ip/settings': SlidersHorizontal, 'ip/dhcp-client': Download, 'ip/dhcp-server': Upload,
  'ip/dhcp-server/lease': Monitor, 'ip/dhcp-server/network': Network, 'ip/pool': Boxes, 'ip/dns': Globe, 'ip/dns/static': BookMarked,
  'ip/firewall/filter': ShieldCheck, 'ip/firewall/nat': Shuffle, 'ip/firewall/mangle': Tag, 'ip/firewall/raw': ShieldAlert,
  'ip/firewall/address-list': ListChecks, 'ip/firewall/connection': Activity, 'ip/service': KeyRound, 'ip/cloud': Cloud, 'ip/upnp': Plug,
  'tool/netwatch': Radar, 'queue/simple': Gauge, 'system/identity': Tag, 'system/clock': Clock, 'system/ntp/client': Timer,
  'system/scheduler': CalendarClock, 'system/script': FileCode2, 'system/package': Package, user: User, 'user/group': Users, file: FileArchive,
}
const iconFor = (m: { path: string; group: string }) => MENU_ICON[m.path] ?? GROUP_ICON[m.group] ?? Wrench

function Catalog() {
  const [q, setQ] = useState('')
  const groups = useMemo(() => {
    const out: [string, typeof MENUS][] = []
    for (const m of MENUS) {
      if (q && !`${m.title} ${m.path} ${m.group} ${menuHint(m.path) ?? ''}`.toLowerCase().includes(q.toLowerCase())) continue
      const g = out.find(([name]) => name === m.group)
      if (g) g[1].push(m)
      else out.push([m.group, [m]])
    }
    return out
  }, [q])
  return (
    <div className="grid gap-7">
      <div className="flex flex-wrap items-end gap-4">
        <div className="min-w-0 flex-1">
          <h1 className="text-2xl font-bold tracking-tight">고급 설정</h1>
          <p className="mt-1 max-w-2xl text-sm text-muted-foreground">RouterOS의 모든 설정 메뉴입니다. 각 메뉴에서 항목을 보고, 누르면 한국어 해석과 함께 하나하나 고칠 수 있습니다. 바꾼 내용은 변경 기록에서 되돌릴 수 있습니다.</p>
        </div>
        <div className="relative w-full sm:w-80">
          <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground" />
          <Input autoFocus className="h-10 pl-9" placeholder="메뉴 찾기 (예: DNS, 포트, 경로)" value={q} onChange={(e) => setQ(e.target.value)} />
        </div>
      </div>
      {groups.map(([g, items]) => {
        const GIcon = GROUP_ICON[g] ?? Wrench
        return (
          <section key={g}>
            <h2 className="mb-3 flex items-center gap-2 text-base font-bold"><GIcon className="size-4 text-muted-foreground" />{g}</h2>
            <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 xl:grid-cols-3">
              {items.map((m) => {
                const Icon = iconFor(m)
                return (
                  <Link key={m.path} to={`/raw?path=${m.path}`} className="group flex gap-3 rounded-xl border bg-card p-3.5 shadow-(--shadow-card) transition-colors hover:border-brand/40 hover:bg-brand-soft/40">
                    <IconTile icon={Icon} tone="brand" />
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-1.5 font-semibold">
                        <span className="truncate">{m.title}</span>
                        {m.readonly && <span className="rounded bg-muted px-1.5 text-[10.5px] font-normal text-muted-foreground">보기 전용</span>}
                        <ChevronRight className="ml-auto size-4 shrink-0 text-muted-foreground/50 transition-transform group-hover:translate-x-0.5" />
                      </div>
                      {menuHint(m.path) && <p className="mt-0.5 line-clamp-2 text-[13px] leading-snug text-muted-foreground">{menuHint(m.path)}</p>}
                      <div className="mt-1.5 font-mono text-[10.5px] text-muted-foreground/70">/{m.path}</div>
                    </div>
                  </Link>
                )
              })}
            </div>
          </section>
        )
      })}
      {!groups.length && <Card><Empty>찾는 메뉴 없음</Empty></Card>}
    </div>
  )
}

export default function Raw() {
  const [params] = useSearchParams()
  const path = params.get('path')
  if (!path) return <Catalog />
  return <RawView key={path} path={path} />
}

function RawView({ path }: { path: string }) {
  const [params, setParams] = useSearchParams()
  const openId = params.get('id')
  const [q, setQ] = useState('')
  const [adding, setAdding] = useState(false)
  const ctx = useFieldContext()
  const menu = menuOf(path)
  const data = useQuery({ queryKey: ['raw', path], queryFn: () => get<Row[] | Record<string, string>>(path) })

  const isList = Array.isArray(data.data)
  const rows = useMemo(() => (isList ? (data.data as Row[]) : []), [isList, data.data])
  const names = useIpNames()
  const sample = useMemo(() => [...new Set(rows.flatMap((r) => Object.keys(r)))], [rows])
  const cols = useMemo(() => {
    if (menu.columns.length) return menu.columns
    return sample.filter((k) => !isReadonly(k) && k !== 'disabled').slice(0, 6)
  }, [menu.columns, sample])
  const hasToggle = !menu.readonly && rows.some((r) => 'disabled' in r)
  const matched = rows.filter((r) => !q || `${Object.values(r).join(' ')} ${names[(r['src-address'] || '').split(':')[0]] ?? ''} ${names[(r['dst-address'] || '').split(':')[0]] ?? ''}`.toLowerCase().includes(q.toLowerCase()))
  const visible = matched.slice(0, menu.limit ?? 5000)
  const open = rows.find((r) => r['.id'] === openId)

  let content
  if (data.isError) content = <ErrorCard error={data.error} />
  else if (!data.data) content = <Loading />
  else if (!isList) content = <SingleForm key={JSON.stringify(data.data)} path={path} data={data.data as Record<string, string>} ctx={ctx} />
  else {
    content = (
      <>
        <div className="mb-3 flex flex-wrap items-center gap-2">
          <Input className="w-64" placeholder="이 메뉴에서 검색" value={q} onChange={(e) => setQ(e.target.value)} />
          <Badge variant="secondary">{matched.length > visible.length ? `${visible.length}개 표시 / ${matched.length}개` : `${visible.length}개`}</Badge>
          <div className="flex-1" />
          {!menu.readonly && <Button onClick={() => setAdding(true)}><Plus />추가</Button>}
        </div>
        <Card className="py-0">
          <Table>
            <TableHeader>
              <TableRow>
                {cols.map((c) => <TableHead key={c}>{fieldDef(c).label}</TableHead>)}
                {hasToggle && <TableHead className="w-16">사용</TableHead>}
              </TableRow>
            </TableHeader>
            <TableBody>
              {visible.map((r, i) => (
                <TableRow
                  key={r['.id'] ?? i}
                  className={cn('cursor-pointer', truthy(r.disabled) && 'opacity-50')}
                  onClick={() => r['.id'] && setParams({ path, id: r['.id'] })}
                >
                  {cols.map((c) => <TableCell key={c} className="max-w-56 truncate" title={r[c]}><Cell k={c} v={r[c]} names={names} /></TableCell>)}
                  {hasToggle && (
                    <TableCell onClick={(e) => e.stopPropagation()}>
                      {truthy(r.dynamic) ? null : (
                        <Switch
                          checked={!truthy(r.disabled)}
                          onCheckedChange={(c) => patch(`${path}/${r['.id']}`, { disabled: c ? 'false' : 'true' }, `${menu.title} · ${nameOf(r)} ${c ? '켜기' : '끄기'}`)}
                          aria-label="사용"
                        />
                      )}
                    </TableCell>
                  )}
                </TableRow>
              ))}
            </TableBody>
          </Table>
          {!visible.length && <Empty>{rows.length ? '검색 결과 없음' : '항목 없음'}</Empty>}
        </Card>
      </>
    )
  }

  return (
    <div className="min-w-0">
      <div className="min-w-0">
        <nav className="mb-3 flex items-center gap-1 text-[13px] text-muted-foreground">
          <Link to="/raw" className="hover:text-foreground">고급 설정</Link>
          <ChevronRight className="size-3.5" />
          <span>{menu.group}</span>
          <ChevronRight className="size-3.5" />
          <span className="text-foreground">{menu.title}</span>
        </nav>
        <div className="mb-5 flex items-start gap-3.5">
          <IconTile icon={iconFor(menu)} tone="brand" size="lg" />
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <h1 className="text-2xl font-bold tracking-tight">{menu.title}</h1>
              <Badge variant="outline" className="font-mono font-normal">/{path}</Badge>
            </div>
            {menuHint(path) && <p className="mt-1 text-sm text-muted-foreground">{menuHint(path)}</p>}
          </div>
        </div>
        {content}
      </div>
      {open && <RecordSheet key={open['.id']} path={path} record={open} sample={sample} ctx={ctx} onClose={() => setParams({ path })} />}
      {adding && <RecordSheet path={path} record={null} sample={sample} ctx={ctx} onClose={() => setAdding(false)} />}
    </div>
  )
}
