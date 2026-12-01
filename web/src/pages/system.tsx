import { useEffect, useState } from 'react'
import { toast } from 'sonner'
import { CartesianGrid, Line, LineChart, ResponsiveContainer, Tooltip, YAxis } from 'recharts'
import { Legend, SERIES, axisTick, tooltipStyle } from '@/components/charts'
import { Archive, FileDown, Pencil, Power } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Card, CardAction, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import { Switch } from '@/components/ui/switch'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table'
import { Empty, ErrorCard, KV, Loading, PageHeader, Section, ToneBadge } from '@/components/common'
import { useDialogs } from '@/components/dialogs'
import { logout, useSession } from '@/lib/auth'
import { get, patch, post, truthy, type Row } from '@/lib/api'
import { useList, useOne } from '@/lib/query'
import { bytes, humanDuration, parseDuration, stamp } from '@/lib/format'

type Obj = Record<string, string>
const SVC_HINT: Record<string, string> = {
  ftp: '파일 주고받기', ssh: '명령어 터미널 접속', telnet: '암호화 없는 터미널 접속', www: '웹 관리 화면과 REST API', 'www-ssl': '암호화된 웹 관리',
  winbox: 'MikroTik 전용 관리 프로그램', api: '프로그램 연동용', 'api-ssl': '프로그램 연동용 (암호화)',
}
const SVC_LABEL: Record<string, string> = {
  ftp: 'FTP', ssh: 'SSH', telnet: 'Telnet', www: '웹 (이 화면이 씀)', 'www-ssl': '웹 HTTPS',
  winbox: 'WinBox', api: 'API', 'api-ssl': 'API SSL',
}

export default function System() {
  const res = useOne<Obj>('system/resource')
  const identity = useOne<Obj>('system/identity')
  const rb = useOne<Obj>('system/routerboard')
  const clock = useOne<Obj>('system/clock')
  const dns = useOne<Obj>('ip/dns')
  const services = useList('ip/service')
  const users = useList('user')
  const files = useList('file', { refetchInterval: 10000 })
  const { confirm, form } = useDialogs()
  const session = useSession()

  if (res.isError) return <ErrorCard error={res.error} />
  if (!res.data || !identity.data || !dns.data || !services.data || !users.data) return <Loading />

  const r = res.data
  const svc = services.data.filter((s) => !truthy(s.dynamic))
  const backups = (files.data ?? []).filter((f) => /\.(backup|rsc)$/.test(f.name)).sort((a, b) => (b['last-modified'] || '').localeCompare(a['last-modified'] || ''))

  const rename = async () => {
    const v = await form({ title: '장비 이름', fields: [{ name: 'name', label: '이름', value: identity.data!.name, required: true }] })
    if (v) await post('system/identity/set', { name: v.name }, '장비 이름 변경')
  }
  const editDns = async () => {
    const v = await form({
      title: 'DNS',
      fields: [
        { name: 'servers', label: '직접 지정 서버', value: dns.data!.servers, placeholder: '1.1.1.1,8.8.8.8', mono: true },
        { name: 'remote', label: '내부 기기 DNS 응답', type: 'toggle', value: truthy(dns.data!['allow-remote-requests']) },
      ],
    })
    if (v) await post('ip/dns/set', { servers: v.servers, 'allow-remote-requests': v.remote ? 'yes' : 'no' }, 'DNS 설정 변경')
  }
  const toggleSvc = async (s: Row, on: boolean) => {
    if (!on && s.name === 'www') {
      const ok = await confirm({
        title: '웹 서비스 끄기',
        message: '이 화면은 웹(REST API) 서비스로 라우터와 통신합니다. 끄면 화면이 바로 멈추고, WinBox나 SSH로 접속해 다시 켜야 합니다.',
        okLabel: '끄기', danger: true, typed: 'www 끄기',
      })
      if (!ok) return
    }
    await patch(`ip/service/${s['.id']}`, { disabled: on ? 'false' : 'true' }, `${s.name} ${on ? '켜기' : '끄기'}`)
  }
  const svcAddr = async (s: Row) => {
    const v = await form({ title: `${SVC_LABEL[s.name] || s.name} 접속 허용 주소`, fields: [{ name: 'address', label: '허용할 주소·대역 (쉼표로 구분, 비우면 제한 없음)', value: s.address || '', placeholder: '192.168.88.0/24,10.101.0.0/24', mono: true }] })
    if (!v) return
    if (s.name === 'www' && v.address) {
      const ok = await confirm({ title: '웹 서비스 접근 제한', message: `이 화면을 띄운 컴퓨터가 ${v.address} 범위 밖이면 화면이 멈춥니다.`, okLabel: '적용', danger: true })
      if (!ok) return
    }
    await patch(`ip/service/${s['.id']}`, { address: v.address }, `${s.name} 허용 주소 변경`)
  }
  const password = async (u: Row) => {
    const v = await form({ title: `${u.name} 비밀번호`, okLabel: '변경', fields: [{ name: 'p1', label: '새 비밀번호', type: 'password', required: true }, { name: 'p2', label: '한 번 더', type: 'password', required: true }] })
    if (!v) return
    if (!v.p1 || v.p1 !== v.p2) return void toast.error('비밀번호가 비어 있거나 서로 다릅니다')
    await post('user/set', { '.id': u['.id'], password: v.p1 }, `${u.name} 비밀번호 변경`)
    if (u.name === session.data?.user) {
      toast.info('비밀번호가 바뀌어 다시 로그인해야 합니다')
      await logout()
    }
  }
  const reboot = async () => {
    const ok = await confirm({ title: '라우터 재부팅', message: '재부팅하는 1~2분 동안 사무실 인터넷과 VPN이 모두 끊깁니다.', okLabel: '재부팅', danger: true, typed: '재부팅' })
    if (ok) await post('system/reboot', {}, '재부팅').catch(() => {})
  }

  return (
    <>
      <PageHeader title="시스템" />
      <div className="grid grid-cols-1 gap-3 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle>장비</CardTitle>
            <CardAction className="flex gap-1.5">
              <Button variant="outline" size="sm" onClick={rename}>이름 변경</Button>
              <Button variant="destructive" size="sm" onClick={reboot}><Power />재부팅</Button>
            </CardAction>
          </CardHeader>
          <CardContent>
            <KV rows={[
              ['이름', <b>{identity.data.name}</b>],
              ['모델', r['board-name']],
              ['RouterOS', r.version],
              ['펌웨어', <>{rb.data?.['current-firmware'] ?? '—'}{rb.data?.['upgrade-firmware'] && rb.data['upgrade-firmware'] !== rb.data['current-firmware'] && <ToneBadge tone="warn" className="ml-2">{rb.data['upgrade-firmware']} 적용 대기</ToneBadge>}</>],
              ['시리얼', <span className="font-mono">{rb.data?.['serial-number'] ?? '—'}</span>],
              ['시간', <>{clock.data?.date} {clock.data?.time} <span className="text-muted-foreground">{clock.data?.['time-zone-name']}</span></>],
              ['가동', humanDuration(parseDuration(r.uptime))],
            ]} />
          </CardContent>
        </Card>
        <Card>
          <CardHeader>
            <CardTitle>DNS</CardTitle>
            <CardAction><Button variant="outline" size="sm" onClick={editDns}>변경</Button></CardAction>
          </CardHeader>
          <CardContent>
            <KV rows={[
              ['직접 지정', <span className="font-mono">{dns.data.servers || '없음'}</span>],
              ['통신사 제공', <span className="font-mono">{dns.data['dynamic-servers'] || '없음'}</span>],
              ['내부 기기 DNS 응답', truthy(dns.data['allow-remote-requests']) ? '켜짐' : '꺼짐'],
              ['캐시', `${dns.data['cache-used']} / ${dns.data['cache-size']} KiB`],
            ]} />
          </CardContent>
        </Card>
      </div>

      <LoadHistory />

      <Section title="관리 서비스">
        <Card className="py-0">
          <Table>
            <TableHeader><TableRow><TableHead>서비스</TableHead><TableHead>포트</TableHead><TableHead>접속 허용 주소</TableHead><TableHead className="w-16">사용</TableHead></TableRow></TableHeader>
            <TableBody>
              {svc.map((s) => (
                <TableRow key={s['.id']} className={truthy(s.disabled) ? 'opacity-50' : undefined}>
                  <TableCell className="font-medium">
                    {SVC_LABEL[s.name] || s.name}
                    {['telnet', 'ftp'].includes(s.name) && !truthy(s.disabled) && <ToneBadge tone="warn" className="ml-2">암호화 안 됨</ToneBadge>}
                    {SVC_HINT[s.name] && <div className="text-xs font-normal text-muted-foreground">{SVC_HINT[s.name]}</div>}
                  </TableCell>
                  <TableCell className="font-mono text-xs">{s.port}</TableCell>
                  <TableCell>
                    <Button variant="ghost" size="sm" className="-ml-2.5 font-mono text-xs font-normal" onClick={() => svcAddr(s)}>
                      {s.address || <span className="font-sans text-muted-foreground">제한 없음</span>}<Pencil className="text-muted-foreground" />
                    </Button>
                  </TableCell>
                  <TableCell><Switch checked={!truthy(s.disabled)} onCheckedChange={(c) => toggleSvc(s, c)} aria-label={`${s.name} 사용`} /></TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </Card>
      </Section>

      <Section title="사용자">
        <Card className="py-0">
          <Table>
            <TableHeader><TableRow><TableHead>이름</TableHead><TableHead>권한</TableHead><TableHead>마지막 로그인</TableHead><TableHead>접속 허용 주소</TableHead><TableHead /></TableRow></TableHeader>
            <TableBody>
              {users.data.map((u) => (
                <TableRow key={u['.id']}>
                  <TableCell className="font-medium">{u.name}</TableCell>
                  <TableCell>{({ full: '전체 권한', write: '설정 변경', read: '보기만' } as Record<string, string>)[u.group] || u.group}</TableCell>
                  <TableCell className="text-muted-foreground">{u['last-logged-in'] || '—'}</TableCell>
                  <TableCell className="font-mono text-xs text-muted-foreground">{u.address || <span className="font-sans">제한 없음</span>}</TableCell>
                  <TableCell className="text-right"><Button variant="ghost" size="sm" onClick={() => password(u)}>비밀번호 변경</Button></TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </Card>
      </Section>

      <Section
        title="백업"
        action={<>
          <Button variant="outline" size="sm" onClick={() => { const n = `ui-${stamp()}`; post('export', { file: n }, `설정 ${n}.rsc 내보내기`) }}><FileDown />설정 내보내기</Button>
          <Button size="sm" onClick={() => { const n = `ui-${stamp()}`; post('system/backup/save', { name: n }, `백업 ${n}.backup 생성`) }}><Archive />백업 만들기</Button>
        </>}
      >
        <Card className="py-0">
          <div className="divide-y">
            {backups.map((f) => (
              <div key={f['.id']} className="flex items-center gap-4 px-4 py-2.5 text-sm">
                <span className="flex-1 truncate font-mono text-xs">{f.name}</span>
                <span className="text-muted-foreground">{bytes(f.size)}</span>
                <span className="w-40 text-right text-muted-foreground">{f['last-modified'] || f['creation-time']}</span>
              </div>
            ))}
            {!backups.length && <Empty>라우터에 저장된 백업 없음</Empty>}
          </div>
        </Card>
      </Section>

    </>
  )
}

function LoadHistory() {
  const [hist, setHist] = useState<{ t: number; cpu: number; mem: number }[]>([])
  useEffect(() => {
    let alive = true
    const tick = async () => {
      try {
        const r = await get<Record<string, string>>('system/resource')
        if (!alive) return
        const mem = Math.round(((Number(r['total-memory']) - Number(r['free-memory'])) / Number(r['total-memory'])) * 100)
        setHist((h) => [...h.slice(-99), { t: Date.now(), cpu: Number(r['cpu-load']), mem }])
      } catch { /* next tick */ }
    }
    tick()
    const id = setInterval(tick, 3000)
    return () => { alive = false; clearInterval(id) }
  }, [])
  const last = hist.at(-1)
  return (
    <Card className="mt-3 gap-3 px-5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 className="font-bold">장비 부하 <span className="text-xs font-normal text-muted-foreground">이 화면을 연 뒤 최근 5분</span></h2>
        <Legend items={[{ label: 'CPU', color: SERIES[0], value: last ? `${last.cpu}%` : '—' }, { label: '메모리', color: SERIES[1], value: last ? `${last.mem}%` : '—' }]} />
      </div>
      <div className="h-[160px]">
        <ResponsiveContainer>
          <LineChart data={hist} margin={{ left: 0, right: 4, top: 6, bottom: 0 }}>
            <CartesianGrid vertical={false} stroke="var(--border)" />
            <YAxis width={36} domain={[0, 100]} ticks={[0, 50, 100]} tick={axisTick} tickLine={false} axisLine={false} tickFormatter={(v) => `${v}%`} />
            <Tooltip
              contentStyle={tooltipStyle}
              cursor={{ stroke: 'var(--border)' }}
              labelFormatter={(_, p) => (p?.[0] ? new Date((p[0].payload as { t: number }).t).toLocaleTimeString('ko-KR', { hour12: false }) : '')}
              formatter={(v, k) => [`${v}%`, k === 'cpu' ? 'CPU' : '메모리']}
            />
            <Line dataKey="cpu" stroke={SERIES[0]} strokeWidth={2} dot={false} isAnimationActive={false} />
            <Line dataKey="mem" stroke={SERIES[1]} strokeWidth={2} dot={false} isAnimationActive={false} />
          </LineChart>
        </ResponsiveContainer>
      </div>
    </Card>
  )
}
