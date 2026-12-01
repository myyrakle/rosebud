import { Link } from 'react-router'
import { Area, AreaChart, CartesianGrid, ResponsiveContainer, Tooltip, YAxis } from 'recharts'
import { ArrowDown, ArrowUp, ChevronRight, Cpu, HardDrive, MemoryStick, Monitor, Thermometer, Waypoints } from 'lucide-react'
import { Card } from '@/components/ui/card'
import { ErrorCard, Loading } from '@/components/common'
import { ago, bits, bitsStr, humanDuration, parseDuration } from '@/lib/format'
import { PeerMark } from '@/components/visual'
import { MikroTikSymbol } from '@/components/brand'
import { peerName, type Wan } from '@/lib/router'
import { useOverview } from '@/lib/use-overview'
import { cn } from '@/lib/utils'
import { LogRow } from './logs'
import type { Row } from '@/lib/api'

const TONE_FILL: Record<string, string> = { ok: 'var(--ok)', warn: 'var(--warn)', bad: 'var(--bad)', idle: 'var(--muted-foreground)' }

function Topology({ wans, rates, board }: { wans: Wan[]; rates: Record<string, Row>; board: string }) {
  const W = 760, H = 320, rx = 560, ry = H / 2
  const n = wans.length || 1
  return (
    <svg viewBox={`0 0 ${W} ${H}`} className="h-[320px] w-full" role="img" aria-label="회선 연결도">
      <style>{'@keyframes flow{to{stroke-dashoffset:-24}} @media (prefers-reduced-motion: reduce){.flow{animation:none!important}}'}</style>
      {wans.map((w, i) => {
        const y = 20 + (i * (H - 40)) / Math.max(1, n - 1)
        const rate = rates[w.name]?.['rx-bits-per-second']
        return (
          <g key={w.name}>
            <path
              d={`M168,${y} C 350,${y} 380,${ry} ${rx - 38},${ry}`}
              fill="none"
              stroke={w.active ? 'var(--brand)' : w.disabled ? 'transparent' : 'var(--border)'}
              strokeWidth={w.active ? 2.5 : 1.25}
              strokeDasharray={w.active ? '6 6' : undefined}
              className={w.active ? 'flow' : undefined}
              style={w.active ? { animation: 'flow 1s linear infinite' } : undefined}
            />
            <circle cx={158} cy={y} r={5} fill={TONE_FILL[w.tone]} />
            <text x={146} y={y + 4} textAnchor="end" fontSize={12.5} fontWeight={w.active ? 700 : 500} fill={w.active ? 'var(--brand)' : w.disabled ? 'var(--muted-foreground)' : 'var(--foreground)'}>
              {w.name}
            </text>
            <text x={70} y={y + 4} textAnchor="end" fontSize={10.5} fill="var(--muted-foreground)" style={{ fontVariantNumeric: 'tabular-nums' }}>
              {rate ? bits(rate).join('') : ''}
            </text>
          </g>
        )
      })}
      <rect x={rx - 38} y={ry - 34} width={76} height={68} rx={16} fill="var(--brand-soft)" stroke="var(--brand)" />
      <foreignObject x={rx - 13} y={ry - 26} width={26} height={28}><MikroTikSymbol className="h-7 w-auto text-foreground" /></foreignObject>
      <text x={rx} y={ry + 24} textAnchor="middle" fontSize={11} fontWeight={700} fill="var(--brand)">{board}</text>
      <line x1={rx + 38} x2={W - 76} y1={ry} y2={ry} stroke="var(--border)" strokeWidth={1.5} />
      <rect x={W - 76} y={ry - 24} width={72} height={48} rx={10} fill="var(--card)" stroke="var(--border)" />
      <text x={W - 40} y={ry - 3} textAnchor="middle" fontSize={11.5} fontWeight={700} fill="var(--foreground)">LAN</text>
      <text x={W - 40} y={ry + 13} textAnchor="middle" fontSize={10} fill="var(--muted-foreground)">내부망</text>
    </svg>
  )
}

function StatRow({ icon: Icon, label, value, to, tone }: { icon: typeof Cpu; label: string; value: string; to?: string; tone?: 'warn' | 'bad' }) {
  const body = (
    <div className={cn('flex items-center gap-2.5 border-t py-3 text-sm', to && 'group')}>
      <Icon className="size-4 text-muted-foreground" />
      <span className="text-muted-foreground">{label}</span>
      <span className={cn('ml-auto font-semibold tabular-nums', tone === 'warn' && 'text-warn', tone === 'bad' && 'text-bad')}>{value}</span>
      {to && <ChevronRight className="size-4 text-muted-foreground/50 transition-transform group-hover:translate-x-0.5" />}
    </div>
  )
  return to ? <Link to={to}>{body}</Link> : body
}

const level = (v: number | null, w: number, b: number) => (v == null ? undefined : v >= b ? 'bad' : v >= w ? 'warn' : undefined)

export default function Overview() {
  const d = useOverview()
  if (d.error) return <ErrorCard error={d.error} />
  if (!d.ready) return <Loading />

  const [dv, du] = bits(d.last?.down)
  const [uv, uu] = bits(d.last?.up)
  const peersOn = d.peers.filter(d.peerOnline).length

  return (
    <div className="grid min-w-0 grid-cols-1 gap-4">
      <div className="flex flex-wrap items-center gap-3">
        <h1 className="text-2xl font-bold tracking-tight">개요</h1>
        <span className={cn('inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-[13px] font-semibold', d.current ? 'bg-ok-soft text-ok' : 'bg-bad-soft text-bad')}>
          <span className="size-1.5 rounded-full bg-current" />
          {d.current ? '인터넷 정상' : '인터넷 끊김'}
        </span>
        <span className="ml-auto text-[13px] text-muted-foreground">
          RouterOS {d.r.version} · 가동 {humanDuration(parseDuration(d.r.uptime))}
        </span>
      </div>

      <section className="grid grid-cols-1 gap-4 lg:grid-cols-[minmax(0,1fr)_320px]">
        <Card className="gap-2">
          <div className="flex items-center justify-between px-5">
            <h2 className="font-bold">회선 연결도</h2>
            <Link to="/wan" className="text-[13px] text-muted-foreground hover:text-foreground">
              사용 중 <b className="text-brand">{d.current?.name ?? '—'}</b> · 정상 {d.healthy}/{d.wans.length}
            </Link>
          </div>
          <div className="px-3"><Topology wans={d.wans} rates={d.rates} board={d.r['board-name'] ?? '라우터'} /></div>
        </Card>
        <Card className="gap-1 px-5">
          <h2 className="mb-1 font-bold">장비 상태</h2>
          <StatRow icon={Cpu} label="CPU" value={`${d.cpu}%`} tone={level(d.cpu, 70, 90)} />
          <StatRow icon={MemoryStick} label="메모리" value={`${d.mem}%`} tone={level(d.mem, 70, 90)} />
          <StatRow icon={Thermometer} label="온도" value={d.temp == null ? '—' : `${d.temp}°C`} tone={level(d.temp, 65, 80)} />
          <StatRow icon={HardDrive} label="저장공간" value={`${d.disk}%`} tone={level(d.disk, 80, 95)} />
          <StatRow icon={Monitor} label="접속 기기" value={`${d.online}대`} to="/devices?f=online" />
          <StatRow icon={Waypoints} label="VPN" value={`${peersOn}/${d.peers.length}`} to="/vpn" />
        </Card>
      </section>

      <section className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <Card className="gap-3 px-5">
          <div className="flex flex-wrap items-baseline gap-x-6 gap-y-1">
            <h2 className="font-bold">트래픽</h2>
            <span className="flex items-baseline gap-1 text-[13px] text-muted-foreground">
              <ArrowDown className="size-3.5 self-center text-chart-1" /><b className="text-lg text-chart-1 tabular-nums">{dv}</b>{du}
            </span>
            <span className="flex items-baseline gap-1 text-[13px] text-muted-foreground">
              <ArrowUp className="size-3.5 self-center text-chart-2" /><b className="text-lg text-chart-2 tabular-nums">{uv}</b>{uu}
            </span>
            <span className="ml-auto text-xs text-muted-foreground">ether1 · 최근 3분</span>
          </div>
          <div className="h-[200px]">
            <ResponsiveContainer>
              <AreaChart data={d.samples} margin={{ left: 0, right: 4, top: 8, bottom: 0 }}>
                <defs>
                  <linearGradient id="gDown" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stopColor="var(--chart-1)" stopOpacity={0.22} /><stop offset="1" stopColor="var(--chart-1)" stopOpacity={0} /></linearGradient>
                  <linearGradient id="gUp" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stopColor="var(--chart-2)" stopOpacity={0.16} /><stop offset="1" stopColor="var(--chart-2)" stopOpacity={0} /></linearGradient>
                </defs>
                <CartesianGrid vertical={false} stroke="var(--border)" />
                <YAxis width={44} tickLine={false} axisLine={false} fontSize={11} tick={{ fill: 'var(--muted-foreground)' }} tickFormatter={(v) => `${Math.round(Number(v) / 1e6)}M`} />
                <Tooltip
                  cursor={{ stroke: 'var(--border)' }}
                  contentStyle={{ background: 'var(--popover)', border: '1px solid var(--border)', borderRadius: 8, fontSize: 12 }}
                  labelFormatter={(_, p) => (p?.[0] ? new Date((p[0].payload as { t: number }).t).toLocaleTimeString('ko-KR', { hour12: false }) : '')}
                  formatter={(v, k) => [bitsStr(Number(v)), k === 'down' ? '다운로드' : '업로드']}
                />
                <Area dataKey="down" stroke="var(--chart-1)" fill="url(#gDown)" strokeWidth={2} isAnimationActive={false} />
                <Area dataKey="up" stroke="var(--chart-2)" fill="url(#gUp)" strokeWidth={2} isAnimationActive={false} />
              </AreaChart>
            </ResponsiveContainer>
          </div>
        </Card>

        <Card className="gap-3 px-5">
          <div className="flex items-center justify-between">
            <h2 className="font-bold">VPN</h2>
            <Link to="/vpn" className="text-[13px] text-muted-foreground hover:text-foreground">관리</Link>
          </div>
          {Object.entries(d.groups).map(([itf, list]) => (
            <div key={itf}>
              <div className="mb-1.5 text-xs text-muted-foreground">{itf} · {list.filter(d.peerOnline).length}/{list.length} 연결</div>
              <div className="grid grid-cols-2 gap-1.5 sm:grid-cols-4">
                {list.map((p) => {
                  const on = d.peerOnline(p)
                  return (
                    <div key={p['.id']} className={cn('flex min-w-0 items-center gap-2 rounded-lg border px-2 py-1.5', on ? 'bg-card' : 'bg-muted/40')}>
                      <PeerMark name={peerName(p)} hint={`${p.comment ?? ''} ${itf}`} online={on} size="sm" />
                      <div className="min-w-0">
                        <div className={cn('truncate text-xs font-medium', !on && 'text-muted-foreground')}>{peerName(p)}</div>
                        <div className="truncate text-[10.5px] text-muted-foreground">{p['last-handshake'] ? ago(p['last-handshake']) : '미접속'}</div>
                      </div>
                    </div>
                  )
                })}
              </div>
            </div>
          ))}
          <div className="mt-1 flex items-center justify-between">
            <h2 className="font-bold">최근 경고</h2>
            <Link to="/logs" className="text-[13px] text-muted-foreground hover:text-foreground">전체 로그</Link>
          </div>
          <div className="-mx-5 divide-y border-t">
            {d.alerts.slice(0, 5).map((g) => <LogRow key={g.log['.id']} log={g.log} count={g.count} compact />)}
            {!d.alerts.length && <div className="px-5 py-6 text-sm text-muted-foreground">최근 경고 없음</div>}
          </div>
        </Card>
      </section>
    </div>
  )
}
