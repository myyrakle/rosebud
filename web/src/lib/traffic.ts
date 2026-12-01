import { useEffect, useState } from 'react'
import { command, type Row } from './api'

export type Sample = { t: number; down: number; up: number }

export function useTraffic(ifaces: string[], historyOf = 'ether1') {
  const [samples, setSamples] = useState<Sample[]>([])
  const [rates, setRates] = useState<Record<string, Row>>({})
  const key = ifaces.join(',')
  useEffect(() => {
    if (!key) return
    let alive = true
    const tick = async () => {
      try {
        const mt = await command<Row[]>('interface/monitor-traffic', { interface: key, once: '' })
        if (!alive) return
        const by = Object.fromEntries(mt.map((m) => [m.name, m]))
        setRates(by)
        const h = by[historyOf]
        if (h) {
          setSamples((s) => [
            ...s.slice(-89),
            { t: Date.now(), down: Number(h['rx-bits-per-second']) || 0, up: Number(h['tx-bits-per-second']) || 0 },
          ])
        }
      } catch {
        /* next tick */
      }
    }
    tick()
    const id = setInterval(tick, 2000)
    return () => {
      alive = false
      clearInterval(id)
    }
  }, [key, historyOf])
  return { samples, rates }
}
