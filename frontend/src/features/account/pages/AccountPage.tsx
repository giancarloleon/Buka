import { CircleCheck, MailWarning } from 'lucide-react'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { useMe } from '@/features/auth/api'
import { usePageTitle } from '@/shared/lib/use-page-title'
import { ChangePasswordCard } from '../ChangePasswordCard'
import { SessionsCard } from '../SessionsCard'

export function AccountPage() {
  usePageTitle('Mi cuenta')
  const { data: me } = useMe()
  if (!me) return null

  return (
    <div className="grid gap-6">
      <h1 className="text-2xl font-semibold tracking-tight">Mi cuenta</h1>
      <Card>
        <CardHeader>
          <CardTitle>{me.user.full_name}</CardTitle>
          <CardDescription>Tus datos de acceso a ReservaPro.</CardDescription>
        </CardHeader>
        <CardContent className="flex flex-wrap items-center gap-2 text-sm">
          <span>{me.user.email}</span>
          {me.user.email_verified ? (
            <span className="inline-flex items-center gap-1">
              <CircleCheck aria-hidden="true" className="size-4 text-success" /> Confirmado
            </span>
          ) : (
            <span className="inline-flex items-center gap-1">
              <MailWarning aria-hidden="true" className="size-4" /> Pendiente de confirmar
            </span>
          )}
        </CardContent>
      </Card>
      <ChangePasswordCard />
      <SessionsCard />
    </div>
  )
}
