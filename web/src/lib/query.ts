import { QueryClient, useQuery } from '@tanstack/react-query'
import { get, getList } from './api'

export const queryClient = new QueryClient({
  defaultOptions: { queries: { staleTime: 5_000, refetchOnWindowFocus: true, retry: 1 } },
})

export function useList(path: string, opts: { refetchInterval?: number; enabled?: boolean } = {}) {
  return useQuery({ queryKey: ['list', path], queryFn: () => getList(path), ...opts })
}

export function useOne<T = Record<string, string>>(path: string, opts: { refetchInterval?: number } = {}) {
  return useQuery({ queryKey: ['one', path], queryFn: () => get<T>(path), ...opts })
}
