export function parseDuration(s?: string): number | null {
  if (!s) return null
  let total = 0
  const unit: Record<string, number> = { w: 604800, d: 86400, h: 3600, m: 60, s: 1, ms: 0.001 }
  for (const [, n, u] of String(s).matchAll(/(\d+)(ms|w|d|h|m|s)/g)) total += Number(n) * unit[u]
  return total
}

export function humanDuration(sec: number | null | undefined): string {
  if (sec == null) return '—'
  if (sec < 60) return `${Math.round(sec)}초`
  if (sec < 3600) return `${Math.floor(sec / 60)}분`
  if (sec < 86400) return `${Math.floor(sec / 3600)}시간 ${Math.floor((sec % 3600) / 60)}분`
  return `${Math.floor(sec / 86400)}일 ${Math.floor((sec % 86400) / 3600)}시간`
}

export const ago = (s?: string) => (s ? `${humanDuration(parseDuration(s))} 전` : '—')

export function bits(bps: string | number | undefined): [string, string] {
  const n = Number(bps) || 0
  if (n >= 1e9) return [(n / 1e9).toFixed(2), 'Gbps']
  if (n >= 1e6) return [(n / 1e6).toFixed(1), 'Mbps']
  if (n >= 1e3) return [(n / 1e3).toFixed(0), 'Kbps']
  return [String(n), 'bps']
}
export const bitsStr = (b: string | number | undefined) => bits(b).join(' ')

export function bytes(b: string | number | undefined): string {
  let v = Number(b) || 0
  const u = ['B', 'KB', 'MB', 'GB', 'TB']
  let i = 0
  while (v >= 1024 && i < u.length - 1) {
    v /= 1024
    i++
  }
  return `${v.toFixed(i ? 1 : 0)} ${u[i]}`
}

export const pct = (a: number, b: number) => (b ? Math.round((a / b) * 100) : 0)

export function ipNum(ip: string) {
  return ip.split('.').reduce((n, p) => n * 256 + Number(p), 0)
}

export function netOf(cidr: string) {
  const [ip, len] = cidr.split('/')
  const n = ip.split('.').reduce((a, p) => ((a << 8) >>> 0) + Number(p), 0) >>> 0
  const mask = len === '0' ? 0 : (~0 << (32 - Number(len))) >>> 0
  const net = (n & mask) >>> 0
  return `${[24, 16, 8, 0].map((s) => (net >>> s) & 255).join('.')}/${len}`
}

export const stamp = () => new Date().toISOString().slice(0, 16).replace(/[-:T]/g, '')
