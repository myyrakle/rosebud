import { useMemo } from 'react'
import { ArrowDown, ArrowUp, ChevronsUp, MoreHorizontal } from 'lucide-react'
import { toast } from 'sonner'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card } from '@/components/ui/card'
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu'
import { Switch } from '@/components/ui/switch'
import { Dot, ErrorCard, Loading, PageHeader, ToneBadge } from '@/components/common'
import { useDialogs } from '@/components/dialogs'
import { patch } from '@/lib/api'
import { useWans, type Wan } from '@/lib/router'
import { useTraffic } from '@/lib/traffic'
import { bitsStr } from '@/lib/format'
import { InlineBar, SERIES } from '@/components/charts'
import { cn } from '@/lib/utils'

export default function WanPage() {
  const wans = useWans(10000)
  const { confirm } = useDialogs()
  const names = useMemo(() => (wans.data ?? []).map((w) => w.name), [wans.data])
  const { rates } = useTraffic(names)

  if (wans.isError) return <ErrorCard error={wans.error} />
  if (!wans.data) return <Loading />
  const list = wans.data
  const healthy = list.filter((w) => w.tone === 'ok').length
  const maxRate = Math.max(1e6, ...Object.values(rates).flatMap((r) => [Number(r['rx-bits-per-second'] ?? 0), Number(r['tx-bits-per-second'] ?? 0)]))

  const reorder = async (order: Wan[], label: string) => {
    const slots = list.map((w) => w.distance).sort((a, b) => a - b)
    for (const [i, w] of order.entries()) {
      if (w.distance !== slots[i]) await patch(`ip/route/${w.routeId}`, { distance: String(slots[i]) }, `${w.name} 우선순위 ${slots[i]}`, { quiet: true })
    }
    toast.success(`${label} 완료`)
  }
  const move = (i: number, dir: -1 | 1) => {
    const order = [...list]
    ;[order[i], order[i + dir]] = [order[i + dir], order[i]]
    return reorder(order, `${list[i].name} 순위 변경`)
  }
  const top = async (i: number) => {
    const ok = await confirm({ title: `${list[i].name}을(를) 1순위로`, message: '기본 인터넷 출구가 바뀌면서 진행 중인 연결이 끊길 수 있습니다.', okLabel: '변경', danger: true })
    if (ok) await reorder([list[i], ...list.filter((_, k) => k !== i)], `${list[i].name} 1순위 변경`)
  }
  const toggle = async (w: Wan, on: boolean) => {
    if (!on && w.active) {
      const ok = await confirm({ title: `${w.name} 끄기`, message: '지금 사용 중인 회선입니다. 다음 순위로 넘어가는 동안 연결이 잠깐 끊깁니다.', okLabel: '끄기', danger: true })
      if (!ok) return
    }
    await patch(`ip/route/${w.routeId}`, { disabled: on ? 'false' : 'true' }, `${w.name} ${on ? '켜기' : '끄기'}`)
  }

  return (
    <>
      <PageHeader
        title="인터넷 회선"
        meta={<Badge variant="secondary">{healthy} / {list.length} 정상</Badge>}
        description="순위가 높은 회선부터 씁니다. 라우터가 회선마다 감시 주소로 ping을 보내고, 응답이 없으면 다음 순위로 자동 전환합니다. 전용 출구는 그 내부 IP에서 나가는 연결을 항상 이 회선으로 보내는 설정입니다."
      />
      <Card className="py-0">
        <div className="divide-y">
          {list.map((w, i) => {
            const m = rates[w.name]
            return (
              <div key={w.routeId} className={cn('flex items-center gap-4 px-4 py-3', w.disabled && 'opacity-50', w.active && 'bg-brand-soft/60')}>
                <span className="w-6 shrink-0 text-center text-lg font-semibold text-muted-foreground tabular-nums">{i + 1}</span>
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2">
                    <Dot tone={w.tone} />
                    <span className="font-semibold">{w.name}</span>
                    <span className="font-mono text-sm">{w.ip || '주소 없음'}</span>
                    <ToneBadge tone={w.active ? 'ok' : w.tone === 'ok' ? 'idle' : w.tone}>{w.status}</ToneBadge>
                  </div>
                  <div className="mt-0.5 flex flex-wrap gap-x-4 pl-4 font-mono text-xs text-muted-foreground">
                    <span>게이트웨이 {w.gateway || '—'}</span>
                    <span>감시 {w.probe}</span>
                    {w.vip && <span>전용 출구 {w.vip}</span>}
                  </div>
                </div>
                <div className="hidden w-56 shrink-0 gap-1.5 text-sm whitespace-nowrap tabular-nums sm:grid">
                  <div className="flex justify-end gap-4">
                    <span className="w-24 text-right"><span className="text-chart-1">↓</span> {m ? bitsStr(m['rx-bits-per-second']) : '—'}</span>
                    <span className="w-24 text-right"><span className="text-chart-2">↑</span> {m ? bitsStr(m['tx-bits-per-second']) : '—'}</span>
                  </div>
                  <div className="grid gap-[3px]">
                    <InlineBar value={Number(m?.['rx-bits-per-second'] ?? 0)} max={maxRate} color={SERIES[0]} />
                    <InlineBar value={Number(m?.['tx-bits-per-second'] ?? 0)} max={maxRate} color={SERIES[1]} />
                  </div>
                </div>
                <div className="flex shrink-0 items-center gap-0.5">
                  <Button variant="ghost" size="icon-sm" disabled={i === 0} onClick={() => move(i, -1)} aria-label="위로"><ArrowUp /></Button>
                  <Button variant="ghost" size="icon-sm" disabled={i === list.length - 1} onClick={() => move(i, 1)} aria-label="아래로"><ArrowDown /></Button>
                  <DropdownMenu>
                    <DropdownMenuTrigger render={<Button variant="ghost" size="icon-sm" aria-label="더보기" />}><MoreHorizontal /></DropdownMenuTrigger>
                    <DropdownMenuContent align="end" className="w-36">
                      <DropdownMenuItem disabled={i === 0} onClick={() => top(i)}><ChevronsUp />1순위로</DropdownMenuItem>
                    </DropdownMenuContent>
                  </DropdownMenu>
                  <Switch className="ml-2" checked={!w.disabled} onCheckedChange={(c) => toggle(w, c)} aria-label={`${w.name} 사용`} />
                </div>
              </div>
            )
          })}
        </div>
      </Card>
    </>
  )
}
