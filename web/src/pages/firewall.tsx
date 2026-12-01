import { Link, useSearchParams } from 'react-router'
import { Plus, Wrench, X } from 'lucide-react'
import { Button, buttonVariants } from '@/components/ui/button'
import { Card } from '@/components/ui/card'
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { Empty, ErrorCard, Loading, PageHeader, Section, ToneBadge } from '@/components/common'
import { RuleList } from '@/components/rule-list'
import { useDialogs } from '@/components/dialogs'
import { del, put, truthy, type Row } from '@/lib/api'
import { useList } from '@/lib/query'
import { cn } from '@/lib/utils'

const CHAIN_TITLE: Record<string, string> = {
  input: '라우터로 들어오는 접속',
  forward: '라우터를 거쳐 가는 접속',
  output: '라우터가 내보내는 접속',
  srcnat: '나가는 주소 변환',
  dstnat: '들어오는 주소 변환',
  prerouting: '들어온 직후',
  postrouting: '나가기 직전',
}
const ORDER = ['input', 'forward', 'output', 'srcnat', 'dstnat', 'prerouting']

export default function Firewall() {
  const [params, setParams] = useSearchParams()
  const tab = params.get('tab') || 'filter'
  const filter = useList('ip/firewall/filter')
  const nat = useList('ip/firewall/nat')
  const mangle = useList('ip/firewall/mangle')
  const alist = useList('ip/firewall/address-list')
  const { confirm, form } = useDialogs()

  const err = filter.error || nat.error || mangle.error || alist.error
  if (err) return <ErrorCard error={err} />
  if (!filter.data || !nat.data || !mangle.data || !alist.data) return <Loading />

  const tables: Record<string, [string, Row[]]> = {
    filter: ['ip/firewall/filter', filter.data],
    nat: ['ip/firewall/nat', nat.data],
    mangle: ['ip/firewall/mangle', mangle.data],
  }

  const chains = (rows: Row[]) => [...new Set(rows.map((r) => r.chain))].sort((a, b) => {
    const ia = ORDER.indexOf(a), ib = ORDER.indexOf(b)
    return (ia < 0 ? 99 : ia) - (ib < 0 ? 99 : ib)
  })

  const lists: Record<string, Row[]> = {}
  for (const a of alist.data) (lists[a.list] ||= []).push(a)

  const addAddr = async () => {
    const v = await form({
      title: '주소 추가',
      fields: [
        { name: 'list', label: '목록', required: true, value: Object.keys(lists)[0] || '', suggestions: Object.keys(lists).map((k) => ({ value: k })) },
        { name: 'address', label: '주소', placeholder: '1.2.3.4 또는 1.2.3.0/24', mono: true, required: true },
        { name: 'comment', label: '메모' },
      ],
    })
    if (v) await put('ip/firewall/address-list', v, `${v.list}에 ${v.address} 추가`)
  }
  const removeAddr = async (a: Row) => {
    if (a.list === 'admin-allowed') {
      const ok = await confirm({ title: `${a.address} 삭제`, message: '관리자 원격 접속 허용 목록입니다. 지우면 이 주소에서 라우터에 원격으로 접속할 수 없습니다.', okLabel: '삭제', danger: true })
      if (!ok) return
    }
    await del(`ip/firewall/address-list/${a['.id']}`, `${a.list}에서 ${a.address} 삭제`)
  }

  const rawPath = tab === 'lists' ? 'ip/firewall/address-list' : tables[tab][0]

  return (
    <>
      <PageHeader title="방화벽" description="규칙은 위에서부터 차례로 검사하고, 처음 맞는 규칙의 동작을 따릅니다. 끄면 지우지 않고 잠시 멈춥니다.">
        <Link to={`/raw?path=${rawPath}`} className={buttonVariants({ variant: 'outline' })}><Wrench />고급 편집</Link>
      </PageHeader>
      <Tabs value={tab} onValueChange={(v) => setParams({ tab: String(v) })}>
        <TabsList>
          <TabsTrigger value="filter">허용·차단 {filter.data.length}</TabsTrigger>
          <TabsTrigger value="nat">주소 변환 {nat.data.length}</TabsTrigger>
          <TabsTrigger value="mangle">표시 규칙 {mangle.data.length}</TabsTrigger>
          <TabsTrigger value="lists">주소 목록 {alist.data.length}</TabsTrigger>
        </TabsList>
      </Tabs>

      {tab !== 'lists' && (() => {
        const [table, rows] = tables[tab]
        return chains(rows).map((c) => (
          <Section key={c} title={CHAIN_TITLE[c] || c} meta={<span className="font-mono text-xs text-muted-foreground">{c}</span>}>
            <RuleList rules={rows.filter((r) => r.chain === c)} table={table} all={rows} />
          </Section>
        ))
      })()}

      {tab === 'lists' && (
        <>
          <div className="mt-6 flex justify-end"><Button onClick={addAddr}><Plus />주소 추가</Button></div>
          {Object.entries(lists).map(([name, items]) => (
            <Section key={name} title={name} meta={<ToneBadge>{items.length}</ToneBadge>}>
              <Card className="py-0">
                <div className="divide-y">
                  {items.map((a) => (
                    <div key={a['.id']} className={cn('flex items-center gap-4 px-4 py-2.5 text-sm', truthy(a.disabled) && 'opacity-50')}>
                      <span className="w-44 font-mono text-xs">{a.address}</span>
                      <span className="flex-1 truncate text-muted-foreground">{a.comment}</span>
                      {truthy(a.dynamic)
                        ? <ToneBadge>자동</ToneBadge>
                        : <Button variant="ghost" size="icon-sm" aria-label="삭제" onClick={() => removeAddr(a)}><X /></Button>}
                    </div>
                  ))}
                </div>
              </Card>
            </Section>
          ))}
          {!alist.data.length && <Card className="mt-6"><Empty>주소 목록 없음</Empty></Card>}
        </>
      )}
    </>
  )
}
