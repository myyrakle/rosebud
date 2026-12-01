import { createContext, useCallback, useContext, useRef, useState, type ReactNode } from 'react'
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from '@/components/ui/alert-dialog'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Switch } from '@/components/ui/switch'
import { Textarea } from '@/components/ui/textarea'

export type Field = {
  name: string
  label: string
  type?: 'text' | 'password' | 'select' | 'textarea' | 'toggle'
  value?: string | boolean
  placeholder?: string
  options?: { value: string; label: string }[]
  suggestions?: { value: string; label?: string; fill?: Record<string, string> }[]
  rows?: number
  mono?: boolean
  required?: boolean
}
export type FormValues = Record<string, string | boolean>

type ConfirmOpts = { title: string; message?: ReactNode; okLabel?: string; danger?: boolean; typed?: string }
type FormOpts = { title: string; description?: ReactNode; fields: (Field | Field[])[]; okLabel?: string; wide?: boolean }

type Ctx = {
  confirm: (o: ConfirmOpts) => Promise<boolean>
  form: (o: FormOpts) => Promise<FormValues | null>
}
const DialogCtx = createContext<Ctx | null>(null)

export function useDialogs() {
  const c = useContext(DialogCtx)
  if (!c) throw new Error('DialogProvider missing')
  return c
}

export function DialogProvider({ children }: { children: ReactNode }) {
  const [confirmState, setConfirm] = useState<ConfirmOpts | null>(null)
  const [formState, setForm] = useState<FormOpts | null>(null)
  const resolver = useRef<((v: never) => void) | null>(null)

  const confirm = useCallback((o: ConfirmOpts) => new Promise<boolean>((res) => {
    resolver.current = res as never
    setConfirm(o)
  }), [])
  const form = useCallback((o: FormOpts) => new Promise<FormValues | null>((res) => {
    resolver.current = res as never
    setForm(o)
  }), [])

  const finish = (v: unknown) => {
    resolver.current?.(v as never)
    resolver.current = null
    setConfirm(null)
    setForm(null)
  }

  return (
    <DialogCtx.Provider value={{ confirm, form }}>
      {children}
      {confirmState && <ConfirmDialog opts={confirmState} onDone={finish} />}
      {formState && <FormDialog opts={formState} onDone={finish} />}
    </DialogCtx.Provider>
  )
}

function ConfirmDialog({ opts, onDone }: { opts: ConfirmOpts; onDone: (v: boolean) => void }) {
  const [typed, setTyped] = useState('')
  const blocked = !!opts.typed && typed.trim() !== opts.typed
  return (
    <AlertDialog open onOpenChange={(o) => !o && onDone(false)}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{opts.title}</AlertDialogTitle>
          {opts.message && <AlertDialogDescription>{opts.message}</AlertDialogDescription>}
        </AlertDialogHeader>
        {opts.typed && (
          <div className="grid gap-2">
            <Label htmlFor="typed">“{opts.typed}” 입력</Label>
            <Input id="typed" autoComplete="off" value={typed} onChange={(e) => setTyped(e.target.value)} />
          </div>
        )}
        <AlertDialogFooter>
          <AlertDialogCancel onClick={() => onDone(false)}>취소</AlertDialogCancel>
          <AlertDialogAction
            variant={opts.danger ? 'destructive' : 'default'}
            disabled={blocked}
            onClick={() => onDone(true)}
          >
            {opts.okLabel || '확인'}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}

function FormDialog({ opts, onDone }: { opts: FormOpts; onDone: (v: FormValues | null) => void }) {
  const flat = opts.fields.flat()
  const [values, setValues] = useState<FormValues>(() =>
    Object.fromEntries(flat.map((f) => [f.name, f.value ?? (f.type === 'toggle' ? false : '')])),
  )
  const set = (k: string, v: string | boolean) => setValues((s) => ({ ...s, [k]: v }))
  const missing = flat.some((f) => f.required && !String(values[f.name] ?? '').trim())
  const submit = () => {
    if (missing) return
    const out: FormValues = {}
    for (const [k, v] of Object.entries(values)) out[k] = typeof v === 'string' ? v.trim() : v
    onDone(out)
  }

  const renderField = (f: Field) => {
    const id = `f_${f.name}`
    const v = values[f.name]
    let control: ReactNode
    if (f.type === 'select') {
      control = (
        <Select items={f.options} value={String(v)} onValueChange={(nv) => set(f.name, String(nv ?? ''))}>
          <SelectTrigger id={id} className="w-full"><SelectValue /></SelectTrigger>
          <SelectContent>
            {f.options!.map((o) => <SelectItem key={o.value} value={o.value}>{o.label}</SelectItem>)}
          </SelectContent>
        </Select>
      )
    } else if (f.type === 'textarea') {
      control = <Textarea id={id} rows={f.rows || 6} className="font-mono text-xs" placeholder={f.placeholder} value={String(v)} onChange={(e) => set(f.name, e.target.value)} />
    } else if (f.type === 'toggle') {
      control = <Switch id={id} checked={Boolean(v)} onCheckedChange={(c) => set(f.name, c)} />
    } else {
      control = (
        <>
          <Input
            id={id}
            type={f.type === 'password' ? 'password' : 'text'}
            autoComplete="off"
            className={f.mono ? 'font-mono' : undefined}
            placeholder={f.placeholder}
            value={String(v)}
            list={f.suggestions ? `${id}_list` : undefined}
            onChange={(e) => {
              const val = e.target.value
              const hit = f.suggestions?.find((x) => x.value === val)
              setValues((st) => {
                const next = { ...st, [f.name]: val }
                if (hit?.fill) for (const [k, fv] of Object.entries(hit.fill)) if (!String(st[k] ?? '').trim()) next[k] = fv
                return next
              })
            }}
          />
          {f.suggestions && (
            <datalist id={`${id}_list`}>
              {f.suggestions.map((s) => <option key={s.value} value={s.value}>{s.label}</option>)}
            </datalist>
          )}
        </>
      )
    }
    return (
      <div key={f.name} className={f.type === 'toggle' ? 'flex items-center justify-between gap-4' : 'grid flex-1 gap-2'}>
        <Label htmlFor={id}>{f.label}{f.required && <span className="text-destructive">*</span>}</Label>
        {control}
      </div>
    )
  }

  return (
    <Dialog open onOpenChange={(o) => !o && onDone(null)}>
      <DialogContent className={opts.wide ? 'sm:max-w-2xl' : undefined}>
        <DialogHeader>
          <DialogTitle>{opts.title}</DialogTitle>
          {opts.description && <DialogDescription>{opts.description}</DialogDescription>}
        </DialogHeader>
        <form
          className="grid gap-4"
          onSubmit={(e) => {
            e.preventDefault()
            submit()
          }}
        >
          {opts.fields.map((f, i) =>
            Array.isArray(f) ? <div key={i} className="flex gap-3">{f.map(renderField)}</div> : renderField(f),
          )}
          <button type="submit" hidden />
        </form>
        <DialogFooter>
          <Button variant="outline" onClick={() => onDone(null)}>취소</Button>
          <Button disabled={missing} onClick={submit}>{opts.okLabel || '저장'}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
