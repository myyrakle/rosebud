import { useQuery } from '@tanstack/react-query'
import { BASE_HEADERS } from './api'
import { queryClient } from './query'

export type Session = { user: string; router: string; idleMinutes: number }

export const SESSION_KEY = ['session'] as const

let endReason: 'expired' | 'logout' | null = null
export const sessionEndReason = () => endReason

export function useSession() {
  return useQuery({
    queryKey: SESSION_KEY,
    queryFn: async (): Promise<Session | null> => {
      const res = await fetch('/_local/session', { headers: BASE_HEADERS })
      if (res.status === 401) return null
      if (!res.ok) throw new Error(`세션 확인 실패 (${res.status})`)
      return res.json()
    },
    staleTime: 60_000,
    retry: false,
  })
}

export async function login(user: string, pass: string) {
  const res = await fetch('/_local/login', { method: 'POST', headers: BASE_HEADERS, body: JSON.stringify({ user, pass }) })
  const json = await res.json().catch(() => null)
  if (!res.ok) throw new Error(json?.message ?? `로그인 실패 (${res.status})`)
  endReason = null
  clearData()
  await queryClient.refetchQueries({ queryKey: SESSION_KEY })
}

export async function logout() {
  await fetch('/_local/logout', { method: 'POST', headers: BASE_HEADERS }).catch(() => {})
  endReason = 'logout'
  queryClient.setQueryData(SESSION_KEY, null)
  clearData()
}

function clearData() {
  queryClient.removeQueries({ predicate: (q) => q.queryKey[0] !== SESSION_KEY[0] })
}

export function expireSession() {
  if (queryClient.getQueryData(SESSION_KEY)) endReason = 'expired'
  queryClient.setQueryData(SESSION_KEY, null)
  clearData()
}
