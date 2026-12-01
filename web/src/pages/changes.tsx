import { useQuery } from '@tanstack/react-query'
import { Undo2 } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card } from '@/components/ui/card'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table'
import { Empty, ErrorCard, Loading, PageHeader, ToneBadge } from '@/components/common'
import { useDialogs } from '@/components/dialogs'
import { getChanges, undoChange, type ChangeEntry } from '@/lib/api'

const VERB = { PATCH: '수정', PUT: '추가', DELETE: '삭제', POST: '실행' }
const mask = (k: string, v: unknown) => (k === 'password' ? '••••' : String(v ?? '∅'))

const undoable = (c: ChangeEntry) =>
  c.ok && !c.undone && (
    ((c.method === 'PATCH' || (c.method === 'POST' && c.path.endsWith('/set'))) && !!c.before) ||
    (c.method === 'PUT' && !!c.after?.['.id']) ||
    (c.method === 'DELETE' && !!c.before)
  )

function Detail({ c }: { c: ChangeEntry }) {
  if ((c.method === 'PATCH' || c.method === 'POST') && c.body && c.before) {
    return (
      <div className="grid gap-0.5">
        {Object.keys(c.body).filter((k) => k !== '.id').map((k) => (
          <div key={k} className="font-mono text-xs">
            <span className="text-muted-foreground">{k}</span> <s className="text-muted-foreground">{mask(k, c.before![k])}</s> → <b>{mask(k, c.body![k])}</b>
          </div>
        ))}
      </div>
    )
  }
  if (c.method === 'PUT') return <span className="font-mono text-xs text-muted-foreground">{Object.entries(c.body || {}).map(([k, v]) => `${k}=${v}`).join(' ')}</span>
  if (c.method === 'DELETE' && c.before) return <span className="font-mono text-xs text-muted-foreground">{c.before.comment || c.before.name || c.before.address}</span>
  if (c.body) return <span className="font-mono text-xs text-muted-foreground">{Object.entries(c.body).map(([k, v]) => `${k}=${mask(k, v)}`).join(' ')}</span>
  return null
}

export default function Changes() {
  const changes = useQuery({ queryKey: ['changes'], queryFn: getChanges })
  const { confirm } = useDialogs()
  if (changes.isError) return <ErrorCard error={changes.error} />
  if (!changes.data) return <Loading />

  return (
    <>
      <PageHeader title="변경 기록" meta={<Badge variant="secondary">{changes.data.length}건</Badge>} />
      <Card className="py-0">
        <Table>
          <TableHeader>
            <TableRow><TableHead>시각</TableHead><TableHead>내용</TableHead><TableHead>대상</TableHead><TableHead>변경</TableHead><TableHead /></TableRow>
          </TableHeader>
          <TableBody>
            {changes.data.map((c) => (
              <TableRow key={c.id} className={c.undone ? 'opacity-50' : undefined}>
                <TableCell className="whitespace-nowrap text-muted-foreground tabular-nums">
                  {new Date(c.ts).toLocaleString('ko-KR', { month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit', second: '2-digit' })}
                </TableCell>
                <TableCell>
                  <div className="flex flex-wrap items-center gap-1.5 font-medium">
                    {c.label || VERB[c.method]}
                    {!c.ok && <ToneBadge tone="bad">실패</ToneBadge>}
                    {c.undone && <ToneBadge>되돌림</ToneBadge>}
                  </div>
                  {c.error && <div className="text-xs text-bad">{c.error.detail || c.error.message}</div>}
                </TableCell>
                <TableCell className="font-mono text-xs text-muted-foreground">{VERB[c.method]} {c.path}</TableCell>
                <TableCell className="max-w-md whitespace-normal"><Detail c={c} /></TableCell>
                <TableCell className="text-right">
                  {undoable(c) && (
                    <Button variant="outline" size="sm" onClick={async () => {
                      if (await confirm({ title: '되돌리기', message: '이 변경 이전 값으로 되돌립니다.', okLabel: '되돌리기' })) await undoChange(c.id)
                    }}><Undo2 />되돌리기</Button>
                  )}
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
        {!changes.data.length && <Empty>아직 변경 없음</Empty>}
      </Card>
    </>
  )
}
