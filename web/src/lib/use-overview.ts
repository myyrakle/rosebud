import { useMemo } from 'react'
import { truthy, type Row } from '@/lib/api'
import { useList, useOne } from '@/lib/query'
import { peerOnline, useWans } from '@/lib/router'
import { useTraffic } from '@/lib/traffic'
import { pct } from '@/lib/format'
import { groupLogs } from '@/pages/logs'

export function useOverview() {
  const res = useOne<Record<string, string>>('system/resource', { refetchInterval: 3000 })
  const identity = useOne<{ name: string }>('system/identity')
  const health = useList('system/health', { refetchInterval: 15000 })
  const wans = useWans(10000)
  const arp = useList('ip/arp', { refetchInterval: 15000 })
  const leases = useList('ip/dhcp-server/lease', { refetchInterval: 30000 })
  const peers = useList('interface/wireguard/peers', { refetchInterval: 15000 })
  const logs = useList('log', { refetchInterval: 15000 })
  const ifaces = useMemo(() => ['ether1', ...(wans.data ?? []).map((w) => w.name).filter((n) => n !== 'ether1')], [wans.data])
  const { samples, rates } = useTraffic(wans.data ? ifaces : [])

  const ready = !!res.data && !!wans.data
  const r = res.data ?? {}
  const list = wans.data ?? []
  const current = list.find((w) => w.active)
  const groups: Record<string, Row[]> = {}
  for (const p of peers.data ?? []) (groups[p.interface] ||= []).push(p)
  const online = (arp.data ?? []).filter((a) => truthy(a.complete) && a.interface === 'bridge').length
  const alerts = groupLogs((logs.data ?? []).filter((l) => /error|warning|critical/.test(l.topics)).reverse()).slice(0, 6)
  const last = samples.at(-1)
  const mem = pct(Number(r['total-memory']) - Number(r['free-memory']), Number(r['total-memory']))
  const disk = pct(Number(r['total-hdd-space']) - Number(r['free-hdd-space']), Number(r['total-hdd-space']))
  const temp = health.data?.find((h) => h.name === 'cpu-temperature')?.value

  return {
    ready, error: res.error, name: identity.data?.name ?? '라우터', r, wans: list, current, rates, samples, last,
    groups, peers: peers.data ?? [], peerOnline, online, leases: leases.data ?? [], alerts, cpu: Number(r['cpu-load'] ?? 0), mem, disk,
    temp: temp ? Number(temp) : null, healthy: list.filter((w) => w.tone === 'ok').length,
  }
}
