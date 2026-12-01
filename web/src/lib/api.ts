import { toast } from 'sonner'
import { queryClient } from './query'

export type Row = Record<string, string> & { '.id': string }

export class ApiError extends Error {
  status: number
  constructor(status: number, json: { detail?: string; message?: string } | null) {
    super(json?.detail || json?.message || `HTTP ${status}`)
    this.status = status
  }
}

export const BASE_HEADERS = { 'content-type': 'application/json', 'x-requested-with': 'rosebud' }

let onUnauthorized: () => void = () => {}
export function setUnauthorizedHandler(fn: () => void) {
  onUnauthorized = fn
}

export async function localFetch(url: string, init: RequestInit = {}) {
  const res = await fetch(url, { ...init, headers: { ...BASE_HEADERS, ...(init.headers ?? {}) } })
  if (res.status === 401) onUnauthorized()
  return res
}

async function request<T>(path: string, init: { method?: string; body?: unknown; label?: string } = {}) {
  const headers: Record<string, string> = { ...BASE_HEADERS }
  if (init.label) headers['x-change-label'] = encodeURIComponent(init.label)
  const res = await localFetch(`/api/${path}`, {
    method: init.method || 'GET',
    headers,
    body: init.body === undefined ? undefined : JSON.stringify(init.body),
  })
  const text = await res.text()
  const json = text ? JSON.parse(text) : null
  if (!res.ok) throw new ApiError(res.status, json)
  return { json: json as T, changeId: res.headers.get('x-change-id') }
}

export async function get<T = unknown>(path: string): Promise<T> {
  return (await request<T>(path)).json
}

export async function getList(path: string): Promise<Row[]> {
  const r = await get<unknown>(path)
  return Array.isArray(r) ? (r as Row[]) : []
}

export async function command<T = unknown>(path: string, body: unknown): Promise<T> {
  return (await request<T>(path, { method: 'POST', body })).json
}

type Method = 'PATCH' | 'PUT' | 'DELETE' | 'POST'

export async function change<T = unknown>(
  method: Method,
  path: string,
  body: unknown,
  label: string,
  { quiet = false } = {},
): Promise<T> {
  try {
    const r = await request<T>(path, { method, body, label })
    if (!quiet) {
      toast.success(`${label} 완료`, {
        action: r.changeId ? { label: '되돌리기', onClick: () => undoChange(r.changeId!) } : undefined,
      })
    }
    return r.json
  } catch (err) {
    toast.error(`${label} 실패`, { description: (err as Error).message })
    throw err
  } finally {
    queryClient.invalidateQueries()
  }
}

export const patch = (path: string, body: unknown, label: string, o?: { quiet?: boolean }) => change('PATCH', path, body, label, o)
export const put = <T = Row>(path: string, body: unknown, label: string, o?: { quiet?: boolean }) => change<T>('PUT', path, body, label, o)
export const del = (path: string, label: string, o?: { quiet?: boolean }) => change('DELETE', path, undefined, label, o)
export const post = (path: string, body: unknown, label: string, o?: { quiet?: boolean }) => change('POST', path, body, label, o)

export async function undoChange(id: string) {
  const res = await localFetch('/_local/undo', { method: 'POST', body: JSON.stringify({ id }) })
  const json = await res.json().catch(() => null)
  if (!res.ok) toast.error('되돌리기 실패', { description: json?.detail || json?.message || String(res.status) })
  else toast.success('되돌렸습니다')
  queryClient.invalidateQueries()
}

export type ChangeEntry = {
  id: string
  ts: string
  method: Method
  path: string
  body: Record<string, string> | null
  before: Record<string, string> | null
  after: Record<string, string> | null
  ok: boolean
  error: { detail?: string; message?: string } | null
  label: string | null
  undone: boolean
  user?: string
}

export async function getChanges(): Promise<ChangeEntry[]> {
  return (await localFetch('/_local/changes')).json()
}

export async function wgKeypair(): Promise<{ publicKey: string; privateKey: string }> {
  return (await localFetch('/_local/wg-keypair', { method: 'POST' })).json()
}

export const truthy = (v: unknown) => v === true || v === 'true' || v === 'yes'
