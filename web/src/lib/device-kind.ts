import {
  Box, CircleHelp, Laptop, Monitor, Printer, Router, Server, Smartphone, Tablet, Tv, Wifi, type LucideIcon,
} from 'lucide-react'

export type DeviceKind = 'laptop' | 'desktop' | 'server' | 'container' | 'phone' | 'tablet' | 'tv' | 'ap' | 'printer' | 'network' | 'unknown'

export const KIND_META: Record<DeviceKind, { label: string; icon: LucideIcon }> = {
  laptop: { label: '노트북', icon: Laptop },
  desktop: { label: '데스크톱', icon: Monitor },
  server: { label: '서버·미니PC', icon: Server },
  container: { label: '가상 머신·컨테이너', icon: Box },
  phone: { label: '휴대폰', icon: Smartphone },
  tablet: { label: '태블릿', icon: Tablet },
  tv: { label: 'TV', icon: Tv },
  ap: { label: '무선 AP·스위치', icon: Wifi },
  printer: { label: '프린터', icon: Printer },
  network: { label: '네트워크 장비', icon: Router },
  unknown: { label: '알 수 없음', icon: CircleHelp },
}

const RULES: [RegExp, DeviceKind][] = [
  [/colima|docker|container|\bvm\b|virtual|qemu|vmware|parallels/, 'container'],
  [/mac\s?mini|minipc|elitemini|venus|nuc|server|nas|synology|proxmox/, 'server'],
  [/wifi|\bap\b|access ?point|switch|davolink|iptime|unifi|tplink|tp-link/, 'ap'],
  [/router|mikrotik|gateway/, 'network'],
  [/iphone|galaxy|sm-|\bs2\d|android|pixel|phone|폰/, 'phone'],
  [/ipad|tab|태블릿/, 'tablet'],
  [/\btv\b|webos|bravia|chromecast|appletv|apple-tv/, 'tv'],
  [/printer|epson|canon|brother|laserjet|프린터/, 'printer'],
  [/macbook|imac|\bmac\b|laptop|notebook|노트북/, 'laptop'],
  [/desktop|windows|\bpc\b|msft|workstation/, 'desktop'],
]

export function guessKind(...hints: (string | undefined)[]): DeviceKind {
  const text = hints.filter(Boolean).join(' ').toLowerCase()
  for (const [re, kind] of RULES) if (re.test(text)) return kind
  return 'unknown'
}

export function initials(name: string) {
  const n = name.trim()
  if (!n) return '?'
  if (/[가-힣]/.test(n)) return n.replace(/\s/g, '').slice(-2)
  const parts = n.split(/[\s._-]+/).filter(Boolean)
  return (parts.length > 1 ? parts[0][0] + parts[1][0] : n.slice(0, 2)).toUpperCase()
}
