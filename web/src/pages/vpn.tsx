import { useState } from 'react'
import { Copy, Download, MoreHorizontal, Plus } from 'lucide-react'
import { toast } from 'sonner'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card } from '@/components/ui/card'
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table'
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Switch } from '@/components/ui/switch'
import { Dot, Empty, ErrorCard, Loading, PageHeader, Section } from '@/components/common'
import { useDialogs } from '@/components/dialogs'
import { PeerMark } from '@/components/visual'
import { BarList, Legend, SERIES } from '@/components/charts'
import { del, patch, put, truthy, wgKeypair, type Row } from '@/lib/api'
import { useList } from '@/lib/query'
import { peerName, peerOnline, wgIp } from '@/lib/router'
import { ago, bytes, netOf } from '@/lib/format'
import { cn } from '@/lib/utils'

export default function Vpn() {
  const ifaces = useList('interface/wireguard')
  const peers = useList('interface/wireguard/peers', { refetchInterval: 10000 })
  const addrs = useList('ip/address')
  const dhcpc = useList('ip/dhcp-client')
  const { confirm, form } = useDialogs()
  const [conf, setConf] = useState<{ name: string; text: string } | null>(null)

  if (peers.isError) return <ErrorCard error={peers.error} />
  if (!ifaces.data || !peers.data || !addrs.data) return <Loading />

  const netFor = (itf: string) => addrs.data!.find((a) => a.interface === itf)?.address || ''
  const nextIp = (itf: string) => {
    const net = netFor(itf).split('/')[0].split('.')
    const used = new Set(peers.data!.filter((p) => p.interface === itf).map(wgIp))
    for (let i = 100; i < 255; i++) {
      const ip = `${net[0]}.${net[1]}.${net[2]}.${i}`
      if (!used.has(ip)) return `${ip}/32`
    }
    return ''
  }

  const edit = async (p: Row) => {
    const v = await form({
      title: `${peerName(p)} 수정`,
      fields: [[{ name: 'name', label: '이름', value: p.name || '' }, { name: 'comment', label: '메모', value: p.comment || '' }], { name: 'allowed', label: '허용 주소', value: p['allowed-address'], mono: true }],
    })
    if (!v) return
    const body: Record<string, string> = {}
    if (v.name !== (p.name || '')) body.name = String(v.name)
    if (v.comment !== (p.comment || '')) body.comment = String(v.comment)
    if (v.allowed !== p['allowed-address']) body['allowed-address'] = String(v.allowed)
    if (Object.keys(body).length) await patch(`interface/wireguard/peers/${p['.id']}`, body, `${peerName(p)} 수정`)
  }
  const remove = async (p: Row) => {
    const ok = await confirm({ title: `${peerName(p)} 삭제`, message: '이 피어로는 더 이상 VPN에 접속할 수 없습니다.', okLabel: '삭제', danger: true })
    if (ok) await del(`interface/wireguard/peers/${p['.id']}`, `${peerName(p)} 피어 삭제`)
  }
  const add = async (first: string) => {
    const wanIp = (dhcpc.data?.find((d) => d.interface === 'ether1')?.address || '').split('/')[0]
    const v = await form({
      title: `${first}에 피어 추가`, okLabel: '추가하고 설정 파일 만들기', wide: true,
      fields: [
        [{ name: 'name', label: '이름', required: true }, { name: 'comment', label: '메모' }],
        [{ name: 'allowed', label: 'VPN 안에서 쓸 주소', value: nextIp(first), mono: true, required: true }, { name: 'endpoint', label: '클라이언트가 접속할 라우터 주소', value: wanIp, mono: true, required: true }],
        { name: 'routes', label: '클라이언트가 VPN으로 보낼 대역 (사무실 내부망)', value: '192.168.88.0/24', mono: true },
        { name: 'pubkey', label: '클라이언트 공개키 (비우면 새로 생성)', mono: true },
      ],
    })
    if (!v) return
    const itf = ifaces.data!.find((i) => i.name === first)!
    const keys = v.pubkey ? { publicKey: String(v.pubkey), privateKey: '' } : await wgKeypair()
    await put('interface/wireguard/peers', { interface: first, 'public-key': keys.publicKey, 'allowed-address': v.allowed, name: v.name, comment: v.comment }, `${v.name || v.allowed} 피어 추가`)
    const net = netFor(first)
    const text = [
      '[Interface]',
      `PrivateKey = ${keys.privateKey || '<클라이언트 개인키>'}`,
      `Address = ${String(v.allowed).split('/')[0]}/${net.split('/')[1] || 32}`,
      '',
      '[Peer]',
      `PublicKey = ${itf['public-key']}`,
      `Endpoint = ${v.endpoint}:${itf['listen-port']}`,
      `AllowedIPs = ${[v.routes, net ? netOf(net) : ''].filter(Boolean).join(', ')}`,
      'PersistentKeepalive = 25',
      '',
    ].join('\n')
    setConf({ name: String(v.name || 'peer'), text })
  }

  const total = peers.data.length
  const on = peers.data.filter(peerOnline).length

  return (
    <>
      <PageHeader title="VPN" meta={<Badge variant="secondary">{on} / {total} 연결</Badge>} description="WireGuard로 밖에서 사무실 내부망에 접속합니다. 최근 3분 안에 신호가 오갔으면 연결된 것으로 봅니다. 피어를 추가하면 접속용 설정 파일을 바로 받을 수 있습니다.">
      </PageHeader>
      <Card className="gap-3 px-5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2 className="font-bold">피어별 데이터</h2>
          <Legend items={[{ label: '받음', color: SERIES[0] }, { label: '보냄', color: SERIES[1] }]} />
        </div>
        <BarList
          items={[...peers.data].filter((p) => Number(p.rx) + Number(p.tx) > 0).sort((a, b) => Number(b.rx) + Number(b.tx) - Number(a.rx) - Number(a.tx)).map((p) => ({
            key: p['.id'],
            lead: <PeerMark name={peerName(p)} hint={`${p.comment ?? ''} ${p.interface}`} online={peerOnline(p)} size="sm" />,
            label: peerName(p),
            sub: p.interface,
            values: [Number(p.rx), Number(p.tx)],
          }))}
          series={[{ label: '받음', color: SERIES[0] }, { label: '보냄', color: SERIES[1] }]}
          format={(v) => bytes(v)}
          empty="아직 데이터를 주고받은 피어가 없음"
        />
      </Card>
      {ifaces.data.map((itf) => {
        const list = peers.data!.filter((p) => p.interface === itf.name)
        return (
          <Section
            key={itf['.id']}
            title={<span className="flex items-center gap-2"><Dot tone={truthy(itf.running) ? 'ok' : 'bad'} />{itf.name}</span>}
            meta={<span className="font-mono text-xs text-muted-foreground">{netFor(itf.name)} · UDP {itf['listen-port']}</span>}
            action={<><span className="text-sm text-muted-foreground">{list.filter(peerOnline).length} / {list.length} 연결</span><Button size="sm" variant="outline" onClick={() => add(itf.name)}><Plus />피어 추가</Button></>}
          >
            <Card className="py-0">
              <Table className="table-fixed">
                <TableHeader>
                  <TableRow>
                    <TableHead className="w-12" />
                    <TableHead>이름</TableHead>
                    <TableHead className="w-40">VPN 주소</TableHead>
                    <TableHead className="w-32">마지막 연결</TableHead>
                    <TableHead className="w-40">접속 위치</TableHead>
                    <TableHead className="w-48 text-right">받음 / 보냄</TableHead>
                    <TableHead className="w-16">사용</TableHead>
                    <TableHead className="w-10" />
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {list.map((p) => (
                    <TableRow key={p['.id']} className={cn(truthy(p.disabled) && 'opacity-50')}>
                      <TableCell><PeerMark name={peerName(p)} hint={`${p.comment ?? ''} ${p.interface}`} online={peerOnline(p)} /></TableCell>
                      <TableCell>
                        <button className="text-left font-medium hover:underline" onClick={() => edit(p)}>{peerName(p)}</button>
                        {p.comment && p.name && <div className="text-xs text-muted-foreground">{p.comment}</div>}
                      </TableCell>
                      <TableCell className="font-mono text-xs">{p['allowed-address']}</TableCell>
                      <TableCell className={cn(!p['last-handshake'] && 'text-muted-foreground')}>{p['last-handshake'] ? ago(p['last-handshake']) : '접속한 적 없음'}</TableCell>
                      <TableCell className="font-mono text-xs text-muted-foreground">{p['current-endpoint-address'] || '—'}</TableCell>
                      <TableCell className="text-right text-muted-foreground tabular-nums">{bytes(p.rx)} / {bytes(p.tx)}</TableCell>
                      <TableCell>
                        <Switch
                          checked={!truthy(p.disabled)}
                          aria-label="사용"
                          onCheckedChange={(c) => patch(`interface/wireguard/peers/${p['.id']}`, { disabled: c ? 'false' : 'true' }, `${peerName(p)} ${c ? '사용' : '중지'}`)}
                        />
                      </TableCell>
                      <TableCell className="text-right">
                        <DropdownMenu>
                          <DropdownMenuTrigger render={<Button variant="ghost" size="icon-sm" aria-label="더보기" />}><MoreHorizontal /></DropdownMenuTrigger>
                          <DropdownMenuContent align="end" className="w-32">
                            <DropdownMenuItem onClick={() => edit(p)}>수정</DropdownMenuItem>
                            <DropdownMenuItem variant="destructive" onClick={() => remove(p)}>삭제</DropdownMenuItem>
                          </DropdownMenuContent>
                        </DropdownMenu>
                      </TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
              {!list.length && <Empty>피어 없음</Empty>}
            </Card>
          </Section>
        )
      })}

      <Dialog open={!!conf} onOpenChange={(o) => !o && setConf(null)}>
        <DialogContent className="sm:max-w-2xl">
          <DialogHeader><DialogTitle>{conf?.name} 클라이언트 설정</DialogTitle></DialogHeader>
          <pre className="overflow-auto rounded-lg bg-muted p-3 font-mono text-xs">{conf?.text}</pre>
          <DialogFooter>
            <Button variant="outline" onClick={() => {
              const a = document.createElement('a')
              a.href = URL.createObjectURL(new Blob([conf!.text], { type: 'text/plain' }))
              a.download = `${conf!.name.replace(/[^\w가-힣.-]/g, '_')}.conf`
              a.click()
            }}><Download />파일로 저장</Button>
            <Button variant="outline" onClick={async () => { await navigator.clipboard.writeText(conf!.text); toast.success('복사됨') }}><Copy />복사</Button>
            <Button onClick={() => setConf(null)}>닫기</Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  )
}
