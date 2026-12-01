import { useState, type FormEvent } from 'react'
import { Loader2, LockKeyhole } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { MikroTikLogo } from '@/components/brand'
import { login } from '@/lib/auth'

export default function LoginPage({ expired = false }: { expired?: boolean }) {
  const [user, setUser] = useState('admin')
  const [pass, setPass] = useState('')
  const [error, setError] = useState<string | null>(expired ? '로그인이 만료되었습니다. 다시 로그인하세요.' : null)
  const [busy, setBusy] = useState(false)

  const submit = async (e: FormEvent) => {
    e.preventDefault()
    if (!user || !pass) return
    setBusy(true)
    setError(null)
    try {
      await login(user.trim(), pass)
    } catch (err) {
      setError((err as Error).message)
      setPass('')
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="grid min-h-svh place-items-center bg-background px-4">
      <div className="w-full max-w-[380px]">
        <MikroTikLogo className="mx-auto mb-8 h-6 w-auto text-foreground" />
        <form onSubmit={submit} className="grid gap-5 rounded-2xl border bg-card p-7 shadow-(--shadow-card)">
          <div>
            <h1 className="text-xl font-bold tracking-tight">라우터 관리 로그인</h1>
            <p className="mt-1 text-sm text-muted-foreground">MikroTik 라우터 계정으로 로그인합니다. 이 계정 권한으로 설정을 보고 바꿉니다.</p>
          </div>
          <div className="grid gap-2">
            <Label htmlFor="user">사용자 이름</Label>
            <Input id="user" autoComplete="username" value={user} onChange={(e) => setUser(e.target.value)} className="h-10" />
          </div>
          <div className="grid gap-2">
            <Label htmlFor="pass">비밀번호</Label>
            <Input id="pass" type="password" autoComplete="current-password" autoFocus value={pass} onChange={(e) => setPass(e.target.value)} className="h-10" />
          </div>
          {error && <div role="alert" className="rounded-lg bg-bad-soft px-3 py-2 text-sm text-bad">{error}</div>}
          <Button type="submit" size="lg" className="h-10" disabled={busy || !user || !pass}>
            {busy ? <Loader2 className="animate-spin" /> : <LockKeyhole />}
            로그인
          </Button>
        </form>
        <p className="mt-5 text-center text-xs text-muted-foreground">30분 동안 아무 조작이 없으면 자동으로 로그아웃됩니다.</p>
      </div>
    </div>
  )
}
