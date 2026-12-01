import type { ReactNode } from 'react'
import { Plus, X } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Switch } from '@/components/ui/switch'
import { Textarea } from '@/components/ui/textarea'
import { useList } from '@/lib/query'
import { FIELDS, SECTION_TITLE, displayValue, durationKo, fieldDef, fieldRank, hintOf, isPlainText, isReadonly, sectionOf, type Section } from '@/lib/schema'
import { SelectGroup, SelectLabel } from '@/components/ui/select'
import { cn } from '@/lib/utils'

const EMPTY = '__empty__'
const ORDER: Section[] = ['basic', 'match', 'action', 'advanced', 'status']

export function useFieldContext() {
  const ifaces = useList('interface')
  const lists = useList('interface/list')
  const alist = useList('ip/firewall/address-list')
  return {
    ifaces: (ifaces.data ?? []).map((i) => i.name),
    ifaceLists: (lists.data ?? []).map((i) => i.name),
    addrLists: [...new Set((alist.data ?? []).map((a) => a.list))],
  }
}
export type FieldContext = ReturnType<typeof useFieldContext>

const isBoolValue = (v: string | undefined) => v === 'true' || v === 'false' || v === 'yes' || v === 'no'

export function FieldControl({ k, value, original, onChange, ctx, id }: {
  k: string
  value: string
  original?: string
  onChange: (v: string) => void
  ctx: FieldContext
  id: string
}) {
  const def = fieldDef(k)
  const kind = def.kind || (isBoolValue(original ?? value) ? 'bool' : 'text')

  if (k === 'disabled') {
    const on = !(value === 'true' || value === 'yes')
    return (
      <div className="flex h-8 items-center gap-2">
        <Switch id={id} checked={on} onCheckedChange={(c) => onChange(c ? 'false' : 'true')} />
        <span className={cn('text-sm', on ? 'text-foreground' : 'text-warn')}>{on ? '사용 중' : '멈춤'}</span>
      </div>
    )
  }
  if (kind === 'bool') {
    const yes = (original ?? value) === 'yes' || (original ?? value) === 'no'
    const on = value === 'true' || value === 'yes'
    return (
      <div className="flex h-8 items-center gap-2">
        <Switch id={id} checked={on} onCheckedChange={(c) => onChange(yes ? (c ? 'yes' : 'no') : c ? 'true' : 'false')} />
        <span className="text-sm text-muted-foreground">{on ? '예' : '아니오'}</span>
      </div>
    )
  }
  if (kind === 'flags' && def.options) {
    const neg = value.startsWith('!')
    const set = new Set(value.replace(/^!/, '').split(',').map((x) => x.trim()).filter(Boolean))
    const toggle = (v: string) => {
      const n = new Set(set)
      if (n.has(v)) n.delete(v)
      else n.add(v)
      onChange(def.options!.map(([o]) => o).filter((o) => n.has(o)).join(','))
    }
    return (
      <div id={id} className="grid gap-1.5">
        <div className="flex flex-wrap gap-1.5">
          {def.options.map(([v, l, desc]) => (
            <button
              key={v}
              type="button"
              title={desc}
              aria-pressed={set.has(v)}
              onClick={() => toggle(v)}
              className={cn('h-8 rounded-lg border px-2.5 text-[13px] font-medium transition-colors', set.has(v) ? 'border-brand/40 bg-brand-soft text-brand' : 'bg-card text-muted-foreground hover:bg-muted hover:text-foreground')}
            >
              {l}
            </button>
          ))}
        </div>
        <div className="text-xs text-muted-foreground">
          {neg && '반대로 적용(!) · '}
          {set.size ? def.options.filter(([v]) => set.has(v)).map(([, l, d]) => `${l}${d ? `: ${d}` : ''}`).join(' / ') : '아무것도 고르지 않으면 상태를 가리지 않음'}
        </div>
      </div>
    )
  }
  if (kind === 'enum' && def.options) {
    const opts = def.options.map(([v, l, desc]) => ({ value: v === '' ? EMPTY : v, label: l, desc }))
    if (value && !opts.some((o) => o.value === value)) opts.push({ value, label: value, desc: undefined })
    const cur = opts.find((o) => o.value === (value === '' ? EMPTY : value))
    return (
      <div className="grid gap-1">
        <Select items={opts} value={value === '' ? EMPTY : value} onValueChange={(v) => onChange(v === EMPTY || v == null ? '' : String(v))}>
          <SelectTrigger id={id} className="w-full"><SelectValue placeholder="선택" /></SelectTrigger>
          <SelectContent className="max-w-[min(32rem,90vw)]" alignItemWithTrigger={false}>
            {opts.map((o) => (
              <SelectItem key={o.value} value={o.value} className="items-start py-2">
                <span className="grid gap-0.5">
                  <span className="font-medium">{o.label}</span>
                  {o.desc && <span className="text-xs text-muted-foreground">{o.desc}</span>}
                  {o.value !== EMPTY && o.value !== o.label && <span className="font-mono text-[10.5px] text-muted-foreground/70">{o.value}</span>}
                </span>
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        {cur?.desc && <div className="text-xs text-muted-foreground">{cur.desc}</div>}
      </div>
    )
  }
  if (kind === 'longtext') {
    return <Textarea id={id} rows={5} className="font-mono text-xs" value={value} onChange={(e) => onChange(e.target.value)} />
  }
  const suggestions = kind === 'iface' ? ctx.ifaces : kind === 'ifaceList' ? ctx.ifaceLists : kind === 'addrList' ? ctx.addrLists : null
  const dur = durationKo(value)
  return (
    <div className="flex items-center gap-2">
      <Input
        id={id}
        type={kind === 'secret' ? 'password' : 'text'}
        autoComplete="off"
        className={cn(!isPlainText(k) && 'font-mono text-[13px]')}
        placeholder={kind === 'secret' ? '바꿀 때만 입력' : undefined}
        value={value}
        list={suggestions ? `${id}_dl` : undefined}
        onChange={(e) => onChange(e.target.value)}
      />
      {suggestions && <datalist id={`${id}_dl`}>{suggestions.map((s) => <option key={s} value={s} />)}</datalist>}
      {dur && <span className="shrink-0 text-xs text-muted-foreground">= {dur}</span>}
    </div>
  )
}

export function FieldRow({ k, children, changed, onRemove }: { k: string; children: ReactNode; changed?: boolean; onRemove?: () => void }) {
  const def = fieldDef(k)
  const hint = hintOf(k)
  return (
    <div className={cn('grid gap-x-4 gap-y-1.5 rounded-md px-2 py-2 sm:grid-cols-[minmax(0,220px)_minmax(0,1fr)]', changed && 'bg-warn-soft')}>
      <div className="min-w-0">
        <div className="flex items-center gap-1.5">
          <label htmlFor={`fe_${k}`} className="text-sm font-medium">{def.label}</label>
          {changed && <span className="size-1.5 rounded-full bg-warn" />}
          {onRemove && <button type="button" onClick={onRemove} className="ml-auto text-muted-foreground hover:text-foreground" aria-label="필드 빼기"><X className="size-3.5" /></button>}
        </div>
        {hint && <div className="mt-0.5 text-xs leading-snug text-muted-foreground">{hint}</div>}
        <div className="mt-0.5 font-mono text-[10px] text-muted-foreground/70">{k}</div>
      </div>
      <div className="min-w-0">{children}</div>
    </div>
  )
}

export function StatusRow({ k, v }: { k: string; v: string }) {
  return (
    <div className="grid grid-cols-[minmax(0,200px)_minmax(0,1fr)] gap-4 px-2 py-1 text-sm">
      <div className="truncate text-muted-foreground" title={k}>{fieldDef(k).label}</div>
      <div className="break-all font-mono text-xs leading-5">{displayValue(k, v) || '—'}{durationKo(v) && <span className="ml-2 font-sans text-muted-foreground">{durationKo(v)}</span>}</div>
    </div>
  )
}

export function SectionedFields({ keys, render, status, extra }: { keys: string[]; render: (k: string) => ReactNode; status?: [string, string][]; extra?: ReactNode }) {
  const groups: Partial<Record<Section, string[]>> = {}
  for (const k of [...keys].sort((a, b) => fieldRank(a) - fieldRank(b))) (groups[sectionOf(k)] ||= []).push(k)
  return (
    <div className="grid gap-5">
      {ORDER.filter((s) => s !== 'status' && groups[s]?.length).map((s) => (
        <section key={s}>
          <h3 className="mb-1 px-2 text-xs font-semibold tracking-wide text-muted-foreground">{SECTION_TITLE[s]}</h3>
          <div className="grid gap-0.5">{groups[s]!.map(render)}</div>
        </section>
      ))}
      {extra}
      {status && status.length > 0 && (
        <details className="group rounded-lg border">
          <summary className="cursor-pointer select-none px-3 py-2 text-xs font-semibold text-muted-foreground">
            {SECTION_TITLE.status} · {status.length}개
          </summary>
          <div className="grid gap-0.5 border-t py-2">{status.map(([k, v]) => <StatusRow key={k} k={k} v={v} />)}</div>
        </details>
      )}
    </div>
  )
}

export function AddFieldPicker({ candidates, onAdd }: { candidates: string[]; onAdd: (k: string) => void }) {
  if (!candidates.length) return null
  const items = candidates.map((k) => ({ value: k, label: fieldDef(k).label }))
  const groups: Partial<Record<Section, string[]>> = {}
  for (const k of [...candidates].sort((a, b) => fieldRank(a) - fieldRank(b))) (groups[sectionOf(k)] ||= []).push(k)
  return (
    <Select items={items} value={null} onValueChange={(v) => v && onAdd(String(v))}>
      <SelectTrigger className="w-full border-dashed">
        <span className="flex items-center gap-1.5 text-muted-foreground"><Plus className="size-3.5" />설정 항목 추가</span>
      </SelectTrigger>
      <SelectContent className="max-h-96" alignItemWithTrigger={false}>
        {ORDER.filter((s) => groups[s]?.length).map((s) => (
          <SelectGroup key={s}>
            <SelectLabel>{SECTION_TITLE[s]}</SelectLabel>
            {groups[s]!.map((k) => (
              <SelectItem key={k} value={k}>
                <span>{fieldDef(k).label}</span>
                <span className="ml-auto pl-3 font-mono text-[11px] text-muted-foreground">{k}</span>
              </SelectItem>
            ))}
          </SelectGroup>
        ))}
      </SelectContent>
    </Select>
  )
}

export function candidateKeys(path: string, present: string[], sampleKeys: string[]) {
  const firewall = path.startsWith('ip/firewall/') && path !== 'ip/firewall/address-list'
  const pool = new Set(sampleKeys)
  if (firewall) for (const [k, d] of Object.entries(FIELDS)) if (d.section === 'match' || d.section === 'action') pool.add(k)
  pool.add('comment')
  pool.add('disabled')
  return [...pool].filter((k) => !present.includes(k) && !isReadonly(k) && k !== 'port_' && k !== 'layer7_protocol').sort((a, b) => fieldDef(a).label.localeCompare(fieldDef(b).label, 'ko'))
}

export function FieldButtons({ dirty, onReset, children }: { dirty: number; onReset: () => void; children: ReactNode }) {
  return (
    <div className="flex items-center gap-2">
      {dirty > 0 && <span className="text-sm text-warn">{dirty}개 바뀜</span>}
      {dirty > 0 && <Button variant="ghost" onClick={onReset}>되돌리기</Button>}
      {children}
    </div>
  )
}
