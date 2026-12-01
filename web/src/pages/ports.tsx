import { ArrowRight, MoreHorizontal, Plus } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card } from '@/components/ui/card'
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu'
import { Switch } from '@/components/ui/switch'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table'
import { Empty, ErrorCard, Loading, PageHeader } from '@/components/common'
import { useDialogs, type FormValues } from '@/components/dialogs'
import { del, patch, put, truthy, type Row } from '@/lib/api'
import { useList } from '@/lib/query'
import { bytes } from '@/lib/format'
import { InlineBar } from '@/components/charts'

export default function Ports() {
  const nat = useList('ip/firewall/nat')
  const ifaces = useList('interface')
  const leases = useList('ip/dhcp-server/lease')
  const { confirm, form } = useDialogs()

  if (nat.isError) return <ErrorCard error={nat.error} />
  if (!nat.data || !ifaces.data || !leases.data) return <Loading />

  const rules = nat.data.filter((r) => r.chain === 'dstnat')
  const wanIfaces = ifaces.data.filter((i) => i.name === 'ether1' || i.type === 'macvlan').map((i) => i.name)
  const devName = (ip: string) => {
    const l = leases.data!.find((x) => x.address === ip)
    return l ? l.comment || l['host-name'] || '' : ''
  }

  const openForm = async (r?: Row): Promise<Record<string, string> | null> => {
    const v: FormValues | null = await form({
      title: r ? `${r.comment || '규칙'} 수정` : '포트포워딩 추가',
      okLabel: r ? '저장' : '추가',
      fields: [
        { name: 'comment', label: '이름', value: r?.comment || '' },
        [
          { name: 'protocol', label: '프로토콜', type: 'select', options: [{ value: 'tcp', label: 'TCP' }, { value: 'udp', label: 'UDP' }], value: r?.protocol || 'tcp' },
          { name: 'port', label: '외부 포트', value: r?.['dst-port'] || '', placeholder: '8080', mono: true, required: true },
        ],
        [
          { name: 'to', label: '받을 내부 기기 IP', value: r?.['to-addresses'] || '', placeholder: '192.168.88.x', mono: true, required: true, suggestions: leases.data!.map((l) => ({ value: l.address, label: l.comment || l['host-name'] })) },
          { name: 'toPort', label: '내부 포트', value: r?.['to-ports'] || '', placeholder: '외부 포트와 같음', mono: true },
        ],
        { name: 'iface', label: '들어오는 회선', type: 'select', options: [{ value: '*', label: '모든 회선' }, ...wanIfaces.map((n) => ({ value: n, label: n }))], value: r ? r['in-interface'] || '*' : 'ether1' },
      ],
    })
    if (!v) return null
    const body: Record<string, string> = {
      comment: String(v.comment), protocol: String(v.protocol), 'dst-port': String(v.port),
      'to-addresses': String(v.to), 'to-ports': String(v.toPort || v.port),
    }
    body['in-interface'] = v.iface === '*' ? '' : String(v.iface)
    return body
  }

  const add = async () => {
    const body = await openForm()
    if (!body) return
    if (!body['in-interface']) {
      delete body['in-interface']
      body['dst-address-type'] = 'local'
    }
    await put('ip/firewall/nat', { chain: 'dstnat', action: 'dst-nat', ...body }, `${body.comment || body['dst-port']} 포트포워딩 추가`)
  }
  const edit = async (r: Row) => {
    const body = await openForm(r)
    if (!body) return
    const diff: Record<string, string> = {}
    for (const [k, v] of Object.entries(body)) if ((r[k] || '') !== v) diff[k] = v
    if (Object.keys(diff).length) await patch(`ip/firewall/nat/${r['.id']}`, diff, `${r.comment || '포트포워딩'} 수정`)
  }
  const remove = async (r: Row) => {
    const ok = await confirm({ title: `${r.comment || '규칙'} 삭제`, message: `${r['dst-port']} → ${r['to-addresses']} 전달을 지웁니다.`, okLabel: '삭제', danger: true })
    if (ok) await del(`ip/firewall/nat/${r['.id']}`, `${r.comment || '포트포워딩'} 삭제`)
  }

  return (
    <>
      <PageHeader title="포트포워딩" meta={<Badge variant="secondary">{rules.length}개</Badge>} description="인터넷에서 라우터의 특정 포트로 들어온 접속을 내부 기기로 넘겨줍니다. 외부에서 사무실 서버에 접속할 때 씁니다.">
        <Button onClick={add}><Plus />규칙 추가</Button>
      </PageHeader>
      <Card className="py-0">
        <Table>
          <TableHeader>
            <TableRow>
              <TableHead>이름</TableHead>
              <TableHead>외부</TableHead>
              <TableHead className="w-6" />
              <TableHead>내부</TableHead>
              <TableHead>조건</TableHead>
              <TableHead className="text-right">사용량</TableHead>
              <TableHead>사용</TableHead>
              <TableHead className="w-10" />
            </TableRow>
          </TableHeader>
          <TableBody>
            {rules.map((r) => {
              const cond = [
                r['in-interface'] && `${r['in-interface']} 회선으로 들어올 때`,
                r['in-interface-list'] && `${r['in-interface-list']} 쪽에서 들어올 때`,
                r['src-address'] && (r['src-address'].startsWith('192.168.') ? '사무실 안에서' : `${r['src-address']}에서`),
                r['dst-address'] && `${r['dst-address']}(으)로 올 때`,
                r['dst-address-type'] === 'local' && '라우터 공인 IP로 올 때',
              ].filter(Boolean)
              return (
                <TableRow key={r['.id']} className={truthy(r.disabled) ? 'opacity-50' : undefined}>
                  <TableCell className="font-medium">{r.comment || <span className="text-muted-foreground">이름 없음</span>}</TableCell>
                  <TableCell className="font-mono text-xs">{(r.protocol || 'all').toUpperCase()} {r['dst-port'] || '전체'}</TableCell>
                  <TableCell><ArrowRight className="size-3.5 text-muted-foreground" /></TableCell>
                  <TableCell>
                    <div className="font-mono text-xs">{r['to-addresses']}{r['to-ports'] ? `:${r['to-ports']}` : ''}</div>
                    {devName(r['to-addresses']) && <div className="text-xs text-muted-foreground">{devName(r['to-addresses'])}</div>}
                  </TableCell>
                  <TableCell className="text-muted-foreground">{cond.join(', ') || '모든 곳'}</TableCell>
                  <TableCell className="w-36 text-right text-muted-foreground tabular-nums">
                    {bytes(r.bytes)}
                    <InlineBar value={Number(r.bytes || 0)} max={Math.max(...rules.map((x) => Number(x.bytes || 0)))} className="mt-1" />
                  </TableCell>
                  <TableCell>
                    <Switch checked={!truthy(r.disabled)} onCheckedChange={(c) => patch(`ip/firewall/nat/${r['.id']}`, { disabled: c ? 'false' : 'true' }, `${r.comment || '포트포워딩'} ${c ? '켜기' : '끄기'}`)} />
                  </TableCell>
                  <TableCell className="text-right">
                    <DropdownMenu>
                      <DropdownMenuTrigger render={<Button variant="ghost" size="icon-sm" aria-label="더보기" />}><MoreHorizontal /></DropdownMenuTrigger>
                      <DropdownMenuContent align="end">
                        <DropdownMenuItem onClick={() => edit(r)}>수정</DropdownMenuItem>
                        <DropdownMenuItem variant="destructive" onClick={() => remove(r)}>삭제</DropdownMenuItem>
                      </DropdownMenuContent>
                    </DropdownMenu>
                  </TableCell>
                </TableRow>
              )
            })}
          </TableBody>
        </Table>
        {!rules.length && <Empty>포트포워딩 규칙 없음</Empty>}
      </Card>
    </>
  )
}
