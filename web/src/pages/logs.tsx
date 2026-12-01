import { useMemo, useState } from 'react'
import { Badge } from '@/components/ui/badge'
import { Card } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Switch } from '@/components/ui/switch'
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { FilterChip, IconTile } from '@/components/visual'
import { Cable, FileCode2, Globe, KeyRound, Network, Settings2, Shield, Waypoints, type LucideIcon } from 'lucide-react'
import { Dot, Empty, ErrorCard, Loading, PageHeader } from '@/components/common'
import type { Row } from '@/lib/api'
import { useList } from '@/lib/query'
import { cn } from '@/lib/utils'
import { translateLog } from '@/lib/log-ko'
import { Bar, BarChart, CartesianGrid, ResponsiveContainer, Tooltip, XAxis, YAxis } from 'recharts'
import { Legend, axisTick, tooltipStyle } from '@/components/charts'

const SEV = [
  { key: 'info', label: '정보', color: 'var(--chart-neutral)' },
  { key: 'warn', label: '경고', color: 'var(--warn)' },
  { key: 'bad', label: '오류', color: 'var(--bad)' },
] as const

function parseTime(t: string) {
  const full = t.includes(' ') ? t : `${new Date().toISOString().slice(0, 10)} ${t}`
  return new Date(full.replace(' ', 'T'))
}

function Histogram({ logs }: { logs: Row[] }) {
  const now = new Date()
  now.setMinutes(0, 0, 0)
  const bins = Array.from({ length: 24 }, (_, i) => {
    const start = new Date(now.getTime() - (23 - i) * 3600e3)
    return { h: `${String(start.getHours()).padStart(2, '0')}시`, start: start.getTime(), info: 0, warn: 0, bad: 0 }
  })
  for (const l of logs) {
    const t = parseTime(l.time).getTime()
    const idx = Math.floor((t - bins[0].start) / 3600e3)
    if (idx < 0 || idx > 23) continue
    const lv = level(l.topics)
    bins[idx][lv === 'idle' ? 'info' : lv]++
  }
  const totals = SEV.map((s) => bins.reduce((n, b) => n + b[s.key], 0))
  return (
    <Card className="mb-5 gap-3 px-5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 className="font-bold">최근 24시간 이벤트</h2>
        <Legend items={SEV.map((s, i) => ({ label: s.label, color: s.color, value: totals[i] }))} />
      </div>
      <div className="h-[150px]">
        <ResponsiveContainer>
          <BarChart data={bins} margin={{ left: 0, right: 0, top: 4, bottom: 0 }} barCategoryGap={2}>
            <CartesianGrid vertical={false} stroke="var(--border)" />
            <XAxis dataKey="h" tick={axisTick} tickLine={false} axisLine={false} interval={2} />
            <YAxis width={32} tick={axisTick} tickLine={false} axisLine={false} allowDecimals={false} />
            <Tooltip cursor={{ fill: 'var(--muted)' }} contentStyle={tooltipStyle} formatter={(v, k) => [`${v}건`, SEV.find((s) => s.key === k)?.label ?? k]} />
            {SEV.map((s, i) => (
              <Bar key={s.key} dataKey={s.key} stackId="a" fill={s.color} stroke="var(--card)" strokeWidth={1} radius={i === SEV.length - 1 ? [4, 4, 0, 0] : 0} isAnimationActive={false} />
            ))}
          </BarChart>
        </ResponsiveContainer>
      </div>
    </Card>
  )
}

const CATEGORIES: [string, string, (t: string[]) => boolean, LucideIcon][] = [
  ['login', '로그인', (t) => t.includes('account'), KeyRound],
  ['dhcp', 'IP 배정', (t) => t.includes('dhcp'), Network],
  ['vpn', 'VPN', (t) => t.includes('wireguard'), Waypoints],
  ['iface', '포트·회선', (t) => t.includes('interface') || t.includes('bridge'), Cable],
  ['config', '설정 변경', (t) => t.includes('system') && !t.includes('account'), Settings2],
  ['script', '스크립트', (t) => t.includes('script'), FileCode2],
  ['dns', 'DNS', (t) => t.includes('dns'), Globe],
  ['firewall', '방화벽', (t) => t.includes('firewall'), Shield],
]
const catOf = (topics: string) => {
  const ts = topics.split(',')
  return CATEGORIES.find(([, , f]) => f(ts))
}
const CAT_LABEL: Record<string, string> = {
  account: '로그인', dhcp: 'IP 배정', wireguard: 'VPN', interface: '포트', bridge: '브리지', system: '시스템',
  script: '스크립트', dns: 'DNS', firewall: '방화벽', critical: '심각', error: '오류', warning: '경고',
}

const level = (topics: string) => (/critical|error/.test(topics) ? 'bad' : /warning/.test(topics) ? 'warn' : 'idle') as 'bad' | 'warn' | 'idle'

function dayLabel(date: string) {
  const today = new Date()
  const fmt = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
  const y = new Date(today)
  y.setDate(today.getDate() - 1)
  if (date === fmt(today)) return '오늘'
  if (date === fmt(y)) return '어제'
  const [, m, d] = date.split('-')
  return `${Number(m)}월 ${Number(d)}일`
}

export type LogGroup = { log: Row; count: number; first: string }

const logKey = (l: Row) => `${l.topics}|${(translateLog(l.message) ?? l.message).replace(/\s*\[ignoring repeated messages\]/, '')}`

export function groupLogs(rows: Row[]): LogGroup[] {
  const out: LogGroup[] = []
  for (const l of rows) {
    const last = out.at(-1)
    if (last && logKey(last.log) === logKey(l)) {
      last.count++
      last.first = l.time
    } else out.push({ log: l, count: 1, first: l.time })
  }
  return out
}

export function LogRow({ log, compact = false, count = 1, first }: { log: Row; compact?: boolean; count?: number; first?: string }) {
  const lv = level(log.topics)
  const ts = log.topics.split(',')
  const cat = ts.find((t) => CAT_LABEL[t] && !['critical', 'error', 'warning', 'system'].includes(t)) || (ts.includes('system') ? 'system' : '')
  const [date, time] = log.time.includes(' ') ? log.time.split(' ') : ['', log.time]
  return (
    <div className="flex min-w-0 items-start gap-3 overflow-hidden px-4 py-2 text-sm">
      {compact || !catOf(log.topics) ? <Dot tone={lv} className="mt-1.5" /> : <IconTile icon={catOf(log.topics)![3]} tone={lv} size="sm" title={catOf(log.topics)![1]} />}
      <span className={cn('shrink-0 font-mono text-xs leading-5 whitespace-nowrap text-muted-foreground tabular-nums', compact ? 'w-24' : 'w-16')}>{compact && date ? `${date.slice(5)} ` : ''}{time.slice(0, compact ? 5 : 8)}</span>
      {!compact && <span className="w-16 shrink-0 text-xs leading-5 text-muted-foreground">{catOf(log.topics)?.[1] ?? CAT_LABEL[cat] ?? ''}</span>}
      <span className="min-w-0 flex-1" title={log.message}>
        <span className={cn('block break-words', lv === 'bad' && 'text-bad', lv === 'warn' && 'text-warn', compact && 'truncate')}>
          {translateLog(log.message) ?? log.message}
          {count > 1 && <span className="ml-2 rounded bg-muted px-1.5 py-0.5 text-xs font-medium text-muted-foreground">× {count}{first ? ` · ${first.split(' ').at(-1)!.slice(0, 5)}부터` : ''}</span>}
        </span>
        {!compact && translateLog(log.message) && <span className="block truncate font-mono text-[11px] text-muted-foreground/70">{log.message}</span>}
      </span>
    </div>
  )
}

export default function Logs() {
  const [auto, setAuto] = useState(true)
  const logs = useList('log', { refetchInterval: auto ? 5000 : undefined })
  const [sev, setSev] = useState<'all' | 'warn'>('all')
  const [cats, setCats] = useState<Set<string>>(new Set())
  const [q, setQ] = useState('')

  const rows = useMemo(() => (logs.data ?? [])
    .filter((l) => {
      const ts = l.topics.split(',')
      if (sev === 'warn' && level(l.topics) === 'idle') return false
      if (cats.size && !CATEGORIES.some(([k, , f]) => cats.has(k) && f(ts))) return false
      return !q || `${l.message} ${translateLog(l.message) ?? ''}`.toLowerCase().includes(q.toLowerCase())
    })
    .reverse(), [logs.data, sev, cats, q])

  const days = useMemo(() => {
    const out: [string, Row[]][] = []
    for (const l of rows) {
      const d = l.time.includes(' ') ? l.time.split(' ')[0] : ''
      if (!out.length || out.at(-1)![0] !== d) out.push([d, []])
      out.at(-1)![1].push(l)
    }
    return out.map(([d, list]) => [d, groupLogs(list)] as [string, LogGroup[]])
  }, [rows])

  if (logs.isError) return <ErrorCard error={logs.error} />
  if (!logs.data) return <Loading />
  const warnCount = logs.data.filter((l) => level(l.topics) !== 'idle').length

  return (
    <>
      <PageHeader title="로그" meta={<Badge variant="secondary">{rows.length}건</Badge>}>
        <div className="flex items-center gap-2">
          <Label htmlFor="auto" className="text-muted-foreground">자동 갱신</Label>
          <Switch id="auto" checked={auto} onCheckedChange={setAuto} />
        </div>
      </PageHeader>
      <div className="mb-4 flex flex-wrap items-center gap-2">
        <Tabs value={sev} onValueChange={(v) => setSev(v as 'all' | 'warn')}>
          <TabsList>
            <TabsTrigger value="all">전체</TabsTrigger>
            <TabsTrigger value="warn">경고·오류 {warnCount}</TabsTrigger>
          </TabsList>
        </Tabs>
        <Input className="w-56" placeholder="메시지 검색" value={q} onChange={(e) => setQ(e.target.value)} />
        <div className="flex flex-wrap gap-1.5">
          {CATEGORIES.map(([k, label, , icon]) => (
            <FilterChip key={k} on={cats.has(k)} icon={icon} onClick={() => setCats((s) => {
              const n = new Set(s)
              if (n.has(k)) n.delete(k)
              else n.add(k)
              return n
            })}>{label}</FilterChip>
          ))}
        </div>
      </div>
      <Histogram logs={logs.data} />
      <div className="grid min-w-0 grid-cols-1 gap-5">
        {days.map(([d, list]) => (
          <section key={d} className="min-w-0">
            <h2 className="mb-2 text-sm font-semibold">{d ? dayLabel(d) : '오늘'} <span className="font-normal text-muted-foreground">{list.reduce((n, g) => n + g.count, 0)}건</span></h2>
            <Card className="overflow-hidden py-0">
              <div className="divide-y">{list.map((g) => <LogRow key={g.log['.id']} log={g.log} count={g.count} first={g.first} />)}</div>
            </Card>
          </section>
        ))}
        {!rows.length && <Card><Empty>해당하는 로그 없음</Empty></Card>}
      </div>
    </>
  )
}
