import type { CSSProperties, ReactNode } from 'react'
import { cn } from '@/lib/utils'

export const SERIES = ['var(--chart-1)', 'var(--chart-2)', 'var(--chart-3)', 'var(--chart-4)', 'var(--chart-5)', 'var(--chart-6)'] as const

export const tooltipStyle: CSSProperties = {
  background: 'var(--popover)',
  border: '1px solid var(--border)',
  borderRadius: 8,
  fontSize: 12,
  color: 'var(--popover-foreground)',
  boxShadow: 'var(--shadow-card)',
}
export const axisTick = { fill: 'var(--muted-foreground)', fontSize: 11 }

export function Legend({ items }: { items: { label: string; color: string; value?: ReactNode }[] }) {
  return (
    <div className="flex flex-wrap gap-x-4 gap-y-1 text-xs text-muted-foreground">
      {items.map((i) => (
        <span key={i.label} className="inline-flex items-center gap-1.5">
          <span className="size-2.5 rounded-[3px]" style={{ background: i.color }} />
          {i.label}
          {i.value !== undefined && <span className="font-medium text-foreground tabular-nums">{i.value}</span>}
        </span>
      ))}
    </div>
  )
}

const scale = (v: number, max: number, log: boolean) => {
  if (max <= 0 || v <= 0) return 0
  if (!log) return v / max
  return Math.log10(1 + v) / Math.log10(1 + max)
}

export function InlineBar({ value, max, log = false, color = SERIES[0], className, title }: { value: number; max: number; log?: boolean; color?: string; className?: string; title?: string }) {
  const f = scale(value, max, log)
  return (
    <div className={cn('h-1.5 w-full overflow-hidden rounded-full bg-muted', className)} title={title}>
      <div className="h-full origin-left rounded-full transition-transform duration-500 ease-out" style={{ background: color, transform: `scaleX(${Math.max(f, value > 0 ? 0.02 : 0)})` }} />
    </div>
  )
}

export type BarItem = { key: string; label: ReactNode; values: number[]; sub?: ReactNode; lead?: ReactNode }

export function BarList({ items, series, format, log = false, empty = '데이터 없음' }: {
  items: BarItem[]
  series: { label: string; color: string }[]
  format: (v: number) => string
  log?: boolean
  empty?: string
}) {
  const max = Math.max(0, ...items.flatMap((i) => i.values))
  if (!items.length) return <div className="py-6 text-center text-sm text-muted-foreground">{empty}</div>
  return (
    <div className="grid gap-0.5">
      {items.map((it) => (
        <div
          key={it.key}
          className="grid grid-cols-[minmax(0,10rem)_minmax(0,1fr)_auto] items-center gap-3 rounded-md px-1.5 py-1.5 hover:bg-muted/60"
          title={series.map((s, i) => `${s.label} ${format(it.values[i] ?? 0)}`).join(' · ')}
        >
          <div className="flex min-w-0 items-center gap-2">
            {it.lead}
            <div className="min-w-0">
              <div className="truncate text-[13px] font-medium">{it.label}</div>
              {it.sub && <div className="truncate text-[11px] text-muted-foreground">{it.sub}</div>}
            </div>
          </div>
          <div className="grid gap-[3px]">
            {series.map((s, i) => <InlineBar key={s.label} value={it.values[i] ?? 0} max={max} log={log} color={s.color} />)}
          </div>
          <div className="grid min-w-16 gap-0 text-right text-[11.5px] leading-[15px] tabular-nums">
            {series.map((s, i) => (
              <span key={s.label} className={i ? 'text-muted-foreground' : 'font-medium'}>{format(it.values[i] ?? 0)}</span>
            ))}
          </div>
        </div>
      ))}
    </div>
  )
}

export function SegmentBar({ parts }: { parts: { label: string; value: number; color: string }[] }) {
  const total = parts.reduce((n, p) => n + p.value, 0) || 1
  return (
    <div className="flex h-3 w-full gap-[2px] overflow-hidden rounded-full">
      {parts.filter((p) => p.value > 0).map((p) => (
        <div key={p.label} title={`${p.label} ${p.value}`} className="h-full first:rounded-l-full last:rounded-r-full" style={{ width: `${(p.value / total) * 100}%`, background: p.color }} />
      ))}
    </div>
  )
}
