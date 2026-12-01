import type { ReactNode } from 'react'
import type { LucideIcon } from 'lucide-react'
import { cn } from '@/lib/utils'
import { KIND_META, guessKind, initials, type DeviceKind } from '@/lib/device-kind'
import type { Tone } from '@/lib/router'

const TILE_TONE: Record<Tone | 'brand', string> = {
  ok: 'bg-ok-soft text-ok',
  warn: 'bg-warn-soft text-warn',
  bad: 'bg-bad-soft text-bad',
  idle: 'bg-muted text-muted-foreground',
  brand: 'bg-brand-soft text-brand',
}

export function IconTile({ icon: Icon, tone = 'idle', size = 'md', className, title }: { icon: LucideIcon; tone?: Tone | 'brand'; size?: 'sm' | 'md' | 'lg'; className?: string; title?: string }) {
  return (
    <span
      title={title}
      className={cn(
        'inline-grid shrink-0 place-items-center rounded-lg',
        size === 'sm' && 'size-6 [&_svg]:size-3.5',
        size === 'md' && 'size-8 [&_svg]:size-4',
        size === 'lg' && 'size-10 rounded-xl [&_svg]:size-5',
        TILE_TONE[tone],
        className,
      )}
    >
      <Icon />
    </span>
  )
}

export function DeviceIcon({ kind, online, blocked, size = 'md' }: { kind: DeviceKind; online?: boolean; blocked?: boolean; size?: 'sm' | 'md' | 'lg' }) {
  const meta = KIND_META[kind]
  return (
    <span className="relative inline-flex">
      <IconTile icon={meta.icon} tone={blocked ? 'bad' : online ? 'brand' : 'idle'} size={size} title={meta.label} />
      <span className={cn('absolute -right-0.5 -bottom-0.5 size-2.5 rounded-full ring-2 ring-card', blocked ? 'bg-bad' : online ? 'bg-ok' : 'bg-muted-foreground/40')} />
    </span>
  )
}

const AVATAR_HUES = ['#2563EB', '#7C3AED', '#0891B2', '#C2410C', '#BE185D', '#4D7C0F', '#B45309', '#0F766E']

export function Avatar({ name, online, size = 'md' }: { name: string; online?: boolean; size?: 'sm' | 'md' }) {
  let h = 0
  for (const c of name) h = (h * 31 + c.charCodeAt(0)) >>> 0
  const hue = AVATAR_HUES[h % AVATAR_HUES.length]
  return (
    <span className="relative inline-flex shrink-0">
      <span
        className={cn('inline-grid place-items-center rounded-full font-semibold text-white', size === 'sm' ? 'size-6 text-[10px]' : 'size-8 text-xs', !online && 'opacity-45 grayscale')}
        style={{ background: hue }}
      >
        {initials(name)}
      </span>
      <span className={cn('absolute -right-0.5 -bottom-0.5 size-2.5 rounded-full ring-2 ring-card', online ? 'bg-ok' : 'bg-muted-foreground/40')} />
    </span>
  )
}

export function FilterChip({ on, onClick, icon: Icon, count, children }: { on: boolean; onClick: () => void; icon?: LucideIcon; count?: number; children: ReactNode }) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-pressed={on}
      className={cn(
        'inline-flex h-8 items-center gap-1.5 rounded-lg border px-2.5 text-[13px] font-medium transition-colors',
        on ? 'border-brand/40 bg-brand-soft text-brand' : 'bg-card text-muted-foreground hover:bg-muted hover:text-foreground',
      )}
    >
      {Icon && <Icon className="size-3.5" />}
      {children}
      {count !== undefined && (
        <span className={cn('min-w-5 rounded-md px-1 text-center text-[11px] tabular-nums', on ? 'bg-brand text-white' : 'bg-muted text-muted-foreground')}>{count}</span>
      )}
    </button>
  )
}

export function PeerMark({ name, hint, online, size = 'md' }: { name: string; hint?: string; online: boolean; size?: 'sm' | 'md' }) {
  const kind = guessPeerKind(name, hint)
  if (kind === 'person') return <Avatar name={name} online={online} size={size} />
  const meta = KIND_META[kind]
  return (
    <span className="relative inline-flex">
      <IconTile icon={meta.icon} tone={online ? 'brand' : 'idle'} size={size === 'sm' ? 'sm' : 'md'} title={meta.label} />
      <span className={cn('absolute -right-0.5 -bottom-0.5 size-2.5 rounded-full ring-2 ring-card', online ? 'bg-ok' : 'bg-muted-foreground/40')} />
    </span>
  )
}

function guessPeerKind(name: string, hint?: string): DeviceKind | 'person' {
  const text = `${name} ${hint ?? ''}`.toLowerCase()
  if (/\bvm\b|azure|aws|gcp|cloud|server|서버|node|vps/.test(text)) return 'server'
  const k = guessKind(name, hint)
  return k === 'unknown' ? 'person' : k
}
