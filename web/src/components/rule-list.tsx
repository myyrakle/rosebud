import { Link } from 'react-router'
import {
  ArrowDown, ArrowRightLeft, ArrowUp, Ban, CircleCheck, CircleDot, CircleX, CornerDownRight, FileText, Pencil, Shuffle, Tag, Undo2, Zap, type LucideIcon,
} from 'lucide-react'
import { IconTile } from '@/components/visual'
import { InlineBar, SERIES } from '@/components/charts'

const compact = (n: number) => (n >= 1e9 ? `${(n / 1e9).toFixed(1)}B` : n >= 1e6 ? `${(n / 1e6).toFixed(1)}M` : n >= 1e3 ? `${(n / 1e3).toFixed(1)}K` : String(n))

const ACTION_ICON: Record<string, LucideIcon> = {
  accept: CircleCheck, drop: Ban, reject: CircleX, 'fasttrack-connection': Zap, fasttrack: Zap,
  'dst-nat': ArrowRightLeft, 'src-nat': ArrowRightLeft, masquerade: Shuffle, netmap: ArrowRightLeft, redirect: CornerDownRight,
  'mark-connection': Tag, 'mark-routing': Tag, 'mark-packet': Tag, jump: CornerDownRight, return: Undo2, log: FileText, passthrough: CircleDot,
}
import { Button, buttonVariants } from '@/components/ui/button'
import { Card } from '@/components/ui/card'
import { Switch } from '@/components/ui/switch'
import { Empty, ToneBadge } from '@/components/common'
import { useDialogs } from '@/components/dialogs'
import { patch, post, truthy, type Row } from '@/lib/api'
import { ACTIONS, ruleConditions, ruleTarget } from '@/lib/router'
import { bytes } from '@/lib/format'
import { cn } from '@/lib/utils'

const VERB_COLOR = { ok: 'text-ok', bad: 'text-bad', warn: '', idle: 'text-primary' }

export function RuleList({ rules, table, all }: { rules: Row[]; table: string; all: Row[] }) {
  const { confirm } = useDialogs()
  if (!rules.length) return <Card><Empty>규칙 없음</Empty></Card>

  const editable = rules.filter((r) => !truthy(r.dynamic))
  const maxBytes = Math.max(0, ...rules.map((r) => Number(r.bytes || 0)))
  const toggle = async (r: Row, on: boolean) => {
    if (!on && r.chain === 'input' && r.action === 'accept') {
      const ok = await confirm({
        title: `${r.comment || '규칙'} 끄기`,
        message: '라우터로 들어오는 접속을 허용하던 규칙입니다. 끄면 이 화면에서 라우터에 접속하지 못할 수 있습니다.',
        okLabel: '끄기',
        danger: true,
      })
      if (!ok) return
    }
    await patch(`${table}/${r['.id']}`, { disabled: on ? 'false' : 'true' }, `${r.comment || '규칙'} ${on ? '켜기' : '끄기'}`)
  }
  const move = async (r: Row, dir: -1 | 1) => {
    const i = editable.findIndex((x) => x['.id'] === r['.id'])
    const name = r.comment || '규칙'
    if (dir === -1) return post(`${table}/move`, { numbers: r['.id'], destination: editable[i - 1]['.id'] }, `${name} 위로`)
    const after = editable[i + 1]
    const fi = all.findIndex((x) => x['.id'] === after['.id'])
    const dest = all[fi + 1]
    return post(`${table}/move`, dest ? { numbers: r['.id'], destination: dest['.id'] } : { numbers: r['.id'] }, `${name} 아래로`)
  }

  return (
    <Card className="py-0">
      <div className="divide-y">
        {rules.map((r, i) => {
          const [verb, tone] = ACTIONS[r.action] || [r.action, 'idle']
          const cond = ruleConditions(r)
          const target = ruleTarget(r)
          const dyn = truthy(r.dynamic)
          const ei = editable.findIndex((x) => x['.id'] === r['.id'])
          return (
            <div key={r['.id']} className={cn('flex items-center gap-3 px-4 py-3', truthy(r.disabled) && 'opacity-50')}>
              <span className="w-5 shrink-0 text-right text-xs text-muted-foreground tabular-nums">{i + 1}</span>
              <IconTile icon={ACTION_ICON[r.action] ?? CircleDot} tone={tone === 'ok' ? 'ok' : tone === 'bad' ? 'bad' : 'brand'} title={verb} />
              <div className="min-w-0 flex-1">
                <div className="flex items-center gap-2 font-medium">
                  {r.comment?.startsWith('defconf:') ? (
                    <><ToneBadge>기본</ToneBadge><span className="font-normal text-muted-foreground">{r.comment.slice(8).trim()}</span></>
                  ) : r.comment || <span className="text-muted-foreground">이름 없음</span>}
                  {dyn && <ToneBadge>자동</ToneBadge>}
                </div>
                <div className="mt-0.5 text-sm text-muted-foreground">
                  <span className={cn('font-semibold', VERB_COLOR[tone])}>{verb}</span>
                  {target && <span className="font-mono"> → {target}</span>}
                  <span className="mx-1.5">·</span>
                  {cond.length ? cond.join(', ') : '모든 접속'}
                </div>
              </div>
              <div className="hidden w-36 shrink-0 text-right text-xs text-muted-foreground tabular-nums sm:block" title={`${bytes(r.bytes)} · ${Number(r.packets || 0).toLocaleString()} 패킷`}>
                <div className="flex items-baseline justify-end gap-1.5"><span className="font-medium text-foreground">{bytes(r.bytes)}</span><span>{compact(Number(r.packets || 0))} 패킷</span></div>
                <InlineBar value={Number(r.bytes || 0)} max={maxBytes} log color={tone === 'bad' ? 'var(--bad)' : SERIES[0]} className="mt-1.5" />
              </div>
              {!dyn && (
                <div className="flex shrink-0 items-center gap-0.5">
                  <Button variant="ghost" size="icon-sm" aria-label="위로" disabled={ei <= 0} onClick={() => move(r, -1)}><ArrowUp /></Button>
                  <Button variant="ghost" size="icon-sm" aria-label="아래로" disabled={ei === editable.length - 1} onClick={() => move(r, 1)}><ArrowDown /></Button>
                  <Link className={buttonVariants({ variant: 'ghost', size: 'icon-sm' })} aria-label="편집" to={`/raw?path=${table}&id=${encodeURIComponent(r['.id'])}`}><Pencil /></Link>
                  <Switch className="ml-2" checked={!truthy(r.disabled)} onCheckedChange={(c) => toggle(r, c)} />
                </div>
              )}
            </div>
          )
        })}
      </div>
    </Card>
  )
}
