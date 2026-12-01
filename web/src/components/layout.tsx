import { NavLink, Outlet, useLocation } from 'react-router'
import { useTheme } from 'next-themes'
import {
  Activity, Cable, Globe, History, LayoutDashboard, LogOut, Monitor, MonitorCog, Moon, Settings2, Shield, Sun, Waypoints, Wrench,
} from 'lucide-react'
import {
  Sidebar, SidebarContent, SidebarFooter, SidebarGroup, SidebarGroupContent, SidebarGroupLabel, SidebarHeader, SidebarInset,
  SidebarMenu, SidebarMenuButton, SidebarMenuItem, SidebarProvider, SidebarTrigger,
} from '@/components/ui/sidebar'
import { useOne } from '@/lib/query'
import { MikroTikLogo } from '@/components/brand'
import { Avatar } from '@/components/visual'
import { useDialogs } from '@/components/dialogs'
import { logout, useSession } from '@/lib/auth'
import { cn } from '@/lib/utils'

const MAIN = [
  { to: '/', label: '개요', icon: LayoutDashboard },
  { to: '/devices', label: '기기', icon: Monitor },
  { to: '/wan', label: '인터넷 회선', icon: Globe },
  { to: '/vpn', label: 'VPN', icon: Waypoints },
  { to: '/ports', label: '포트포워딩', icon: Cable },
  { to: '/firewall', label: '방화벽', icon: Shield },
  { to: '/logs', label: '로그', icon: Activity },
  { to: '/system', label: '시스템', icon: Settings2 },
]
const MORE = [
  { to: '/raw', label: '고급 설정', icon: Wrench },
  { to: '/changes', label: '변경 기록', icon: History },
]

const THEMES = [
  { value: 'system', label: '시스템', icon: MonitorCog },
  { value: 'light', label: '라이트', icon: Sun },
  { value: 'dark', label: '다크', icon: Moon },
] as const

function ThemeSwitch() {
  const { theme, setTheme } = useTheme()
  const current = theme ?? 'system'
  return (
    <div role="radiogroup" aria-label="화면 테마" className="grid grid-cols-3 gap-1 rounded-lg bg-muted p-1">
      {THEMES.map((t) => (
        <button
          key={t.value}
          role="radio"
          aria-checked={current === t.value}
          onClick={() => setTheme(t.value)}
          className={cn(
            'flex items-center justify-center gap-1.5 rounded-md py-1.5 text-xs font-medium text-muted-foreground transition-colors hover:text-foreground',
            current === t.value && 'bg-card text-foreground shadow-(--shadow-card)',
          )}
        >
          <t.icon className="size-3.5" />{t.label}
        </button>
      ))}
    </div>
  )
}

function UserBox() {
  const session = useSession()
  const { confirm } = useDialogs()
  if (!session.data) return null
  return (
    <div className="flex items-center gap-2.5 rounded-lg border bg-card px-2.5 py-2">
      <Avatar name={session.data.user} online size="sm" />
      <div className="min-w-0 flex-1">
        <div className="truncate text-[13px] font-semibold text-foreground">{session.data.user}</div>
        <div className="truncate text-[11px] text-muted-foreground">라우터 계정</div>
      </div>
      <button
        type="button"
        aria-label="로그아웃"
        title="로그아웃"
        onClick={async () => {
          if (await confirm({ title: '로그아웃할까요?', okLabel: '로그아웃' })) await logout()
        }}
        className="grid size-8 place-items-center rounded-md text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
      >
        <LogOut className="size-4" />
      </button>
    </div>
  )
}

export function Layout() {
  const { pathname } = useLocation()
  const identity = useOne<{ name: string }>('system/identity', { refetchInterval: 30_000 })
  const resource = useOne<Record<string, string>>('system/resource', { refetchInterval: 60_000 })
  const isActive = (to: string) => (to === '/' ? pathname === '/' : pathname.startsWith(to))

  const menu = (items: typeof MAIN) => (
    <SidebarMenu className="gap-0.5">
      {items.map((it) => (
        <SidebarMenuItem key={it.to}>
          <SidebarMenuButton isActive={isActive(it.to)} render={<NavLink to={it.to} />} className="h-9 gap-2.5 px-2.5 text-[14px] [&_svg]:size-[17px]">
            <it.icon />
            <span>{it.label}</span>
          </SidebarMenuButton>
        </SidebarMenuItem>
      ))}
    </SidebarMenu>
  )

  return (
    <SidebarProvider>
      <Sidebar>
        <SidebarHeader className="px-3 pt-5 pb-3">
          <div className="grid gap-2.5 px-1">
            <MikroTikLogo className="h-[18px] w-auto self-start text-foreground" />
            <div className="flex min-w-0 items-center gap-1.5 text-xs text-muted-foreground">
              <span className={cn('size-1.5 shrink-0 rounded-full', identity.isError ? 'bg-bad' : identity.data ? 'bg-ok' : 'bg-muted-foreground/40')} />
              <span className="truncate font-medium text-foreground">{identity.data?.name ?? '라우터'}</span>
              <span className="truncate">· {resource.data?.['board-name'] ?? '연결 중'}</span>
            </div>
          </div>
        </SidebarHeader>
        <SidebarContent className="px-1.5">
          <SidebarGroup>
            <SidebarGroupContent>{menu(MAIN)}</SidebarGroupContent>
          </SidebarGroup>
          <SidebarGroup>
            <SidebarGroupLabel>관리</SidebarGroupLabel>
            <SidebarGroupContent>{menu(MORE)}</SidebarGroupContent>
          </SidebarGroup>
        </SidebarContent>
        <SidebarFooter className="gap-2.5 p-3">
          <UserBox />
          <ThemeSwitch />
        </SidebarFooter>
      </Sidebar>
      <SidebarInset className="min-w-0">
        <header className="flex h-12 items-center gap-2 border-b px-4 md:hidden">
          <SidebarTrigger />
        </header>
        <div className="mx-auto w-full min-w-0 max-w-[1320px] px-4 py-6 md:px-8 md:py-7">
          <Outlet />
        </div>
      </SidebarInset>
    </SidebarProvider>
  )
}
