import { Card, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { useMe } from '@/features/auth/api'
import { usePageTitle } from '@/shared/lib/use-page-title'
import { ChangePasswordCard } from '../ChangePasswordCard'
import { EmailCard } from '../EmailCard'
import { SessionsCard } from '../SessionsCard'
import { TwoFactorCard } from '../TwoFactorCard'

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
      </Card>
      <EmailCard user={me.user} />
      <ChangePasswordCard />
      <TwoFactorCard />
      <SessionsCard />
    </div>
  )
}
