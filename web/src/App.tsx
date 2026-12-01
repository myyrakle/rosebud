import { BrowserRouter, Route, Routes } from 'react-router'
import { QueryClientProvider } from '@tanstack/react-query'
import { ThemeProvider } from 'next-themes'
import { Toaster } from '@/components/ui/sonner'
import { TooltipProvider } from '@/components/ui/tooltip'
import { DialogProvider } from '@/components/dialogs'
import { Layout } from '@/components/layout'
import { queryClient } from '@/lib/query'
import Overview from '@/pages/overview'
import Devices from '@/pages/devices'
import WanPage from '@/pages/wan'
import Vpn from '@/pages/vpn'
import Ports from '@/pages/ports'
import Firewall from '@/pages/firewall'
import Logs from '@/pages/logs'
import System from '@/pages/system'
import Raw from '@/pages/raw'
import Changes from '@/pages/changes'
import LoginPage from '@/pages/login'
import { Loading } from '@/components/common'
import { setUnauthorizedHandler } from '@/lib/api'
import { expireSession, sessionEndReason, useSession } from '@/lib/auth'
import { useEffect, type ReactNode } from 'react'

function AuthGate({ children }: { children: ReactNode }) {
  const session = useSession()
  useEffect(() => setUnauthorizedHandler(expireSession), [])
  if (session.isPending) return <div className="p-8"><Loading /></div>
  if (!session.data) return <LoginPage expired={sessionEndReason() === 'expired'} />
  return <>{children}</>
}

export default function App() {
  return (
    <ThemeProvider attribute="class" defaultTheme="system" enableSystem disableTransitionOnChange>
      <QueryClientProvider client={queryClient}>
        <TooltipProvider>
          <DialogProvider>
            <AuthGate>
            <BrowserRouter>
              <Routes>
                <Route element={<Layout />}>
                  <Route index element={<Overview />} />
                  <Route path="devices" element={<Devices />} />
                  <Route path="wan" element={<WanPage />} />
                  <Route path="vpn" element={<Vpn />} />
                  <Route path="ports" element={<Ports />} />
                  <Route path="firewall" element={<Firewall />} />
                  <Route path="logs" element={<Logs />} />
                  <Route path="system" element={<System />} />
                  <Route path="raw" element={<Raw />} />
                  <Route path="changes" element={<Changes />} />
                </Route>
              </Routes>
            </BrowserRouter>
            </AuthGate>
          </DialogProvider>
        </TooltipProvider>
        <Toaster position="bottom-center" />
      </QueryClientProvider>
    </ThemeProvider>
  )
}
