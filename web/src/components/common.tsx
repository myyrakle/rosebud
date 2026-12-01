import type { ReactNode } from 'react'
import { cn } from '@/lib/utils'
import { Badge } from '@/components/ui/badge'
import { Card } from '@/components/ui/card'
import { Skeleton } from '@/components/ui/skeleton'
import type { Tone } from '@/lib/router'

const DOT: Record<Tone, string> = {
  ok: 'bg-ok ring-ok-soft',
  warn: 'bg-warn ring-warn-soft',
  bad: 'bg-bad ring-bad-soft',
  idle: 'bg-muted-foreground/40 ring-transparent',
}

export function Dot({ tone = 'idle', className }: { tone?: Tone; className?: string }) {
  return <span className={cn('inline-block size-2 shrink-0 rounded-full ring-[3px]', DOT[tone], className)} />
}

const TONE_BADGE: Record<Tone, string> = {
  ok: 'bg-ok-soft text-ok',
  warn: 'bg-warn-soft text-warn',
  bad: 'bg-bad-soft text-bad',
  idle: 'bg-muted text-muted-foreground',
}

export function ToneBadge({ tone = 'idle', children, className }: { tone?: Tone; children: ReactNode; className?: string }) {
  return <Badge variant="secondary" className={cn('border-0', TONE_BADGE[tone], className)}>{children}</Badge>
}

export function PageHeader({ title, children, meta, description }: { title: ReactNode; children?: ReactNode; meta?: ReactNode; description?: ReactNode }) {
  return (
    <div className="mb-6">
      <div className="flex flex-wrap items-center gap-3">
        <h1 className="text-2xl font-bold tracking-tight">{title}</h1>
        {meta}
        <div className="flex-1" />
        {children}
      </div>
      {description && <p className="mt-1 max-w-3xl text-sm text-muted-foreground">{description}</p>}
    </div>
  )
}

export function Section({ title, action, children, meta }: { title: ReactNode; action?: ReactNode; children: ReactNode; meta?: ReactNode }) {
  return (
    <section className="mt-8">
      <div className="mb-3 flex items-center gap-2">
        <h2 className="text-base font-bold">{title}</h2>
        {meta}
        <div className="flex-1" />
        {action}
      </div>
      {children}
    </section>
  )
}

export function Empty({ children = '항목 없음' }: { children?: ReactNode }) {
  return <div className="py-10 text-center text-sm text-muted-foreground">{children}</div>
}

export function Loading() {
  return (
    <div className="grid gap-3">
      <Skeleton className="h-8 w-48" />
      <Skeleton className="h-40 w-full" />
      <Skeleton className="h-64 w-full" />
    </div>
  )
}

export function ErrorCard({ error }: { error: unknown }) {
  return (
    <Card className="p-5">
      <div className="font-medium">불러오지 못했습니다</div>
      <div className="mt-1 font-mono text-xs text-muted-foreground">{(error as Error)?.message}</div>
    </Card>
  )
}

export function Meter({ value, warn = 70, bad = 90 }: { value: number; warn?: number; bad?: number }) {
  const color = value >= bad ? 'bg-bad' : value >= warn ? 'bg-warn' : 'bg-primary'
  return (
    <div className="mt-2 h-1 overflow-hidden rounded-full bg-muted">
      <div className={cn('h-full rounded-full transition-all duration-500', color)} style={{ width: `${Math.min(100, value)}%` }} />
    </div>
  )
}

export function KV({ rows }: { rows: [ReactNode, ReactNode][] }) {
  return (
    <dl className="grid grid-cols-[auto_1fr] gap-x-6 gap-y-2 text-sm">
      {rows.map(([k, v], i) => (
        <div key={i} className="contents">
          <dt className="text-muted-foreground">{k}</dt>
          <dd className="min-w-0">{v}</dd>
        </div>
      ))}
    </dl>
  )
}
