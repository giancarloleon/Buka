import { Check, Minus } from 'lucide-react'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Skeleton } from '@/components/ui/skeleton'
import { useCanManage, useVocabulary } from '@/features/auth/api'
import { ApiError } from '@/shared/api/client'
import { usePageTitle } from '@/shared/lib/use-page-title'
import type { Vocabulary } from '@/shared/lib/vocabulary'
import { formatMoney } from '@/shared/lib/money'
import { cn } from 'cn'
import { type Billing, type Limits, useBilling } from '../api'

const statusLabels: Record<Billing['status'], string> = {
  trialing: 'Prueba gratuita',
  active: 'Activo',
  expired: 'Periodo terminado',
  free: 'Plan Free',
}

function formatDate(iso: string) {
  return new Intl.DateTimeFormat('es', { dateStyle: 'long' }).format(new Date(iso))
}

function summary(b: Billing): string {
  const until = b.pro_until ? formatDate(b.pro_until) : null
  switch (b.status) {
    case 'trialing': {
      const days = b.trial_days_left ?? 0
      return `Te ${days === 1 ? 'queda 1 día' : `quedan ${days} días`} de prueba de Pro (hasta el ${until}). Después pasarás al plan Free si no activas Pro; no se borra ningún dato. Te avisaremos por email 3 días antes.`
    }
    case 'active':
      return until
        ? `Pro activo hasta el ${until}. Te avisaremos por email 3 días antes de que venza.`
        : 'Pro activo, sin fecha de fin.'
    case 'expired':
      return `Tu periodo Pro terminó el ${until}. Ahora tienes los límites del plan Free; tus datos siguen intactos.`
    case 'free':
      return 'Estás en el plan Free.'
  }
}

export function BillingPage() {
  usePageTitle('Plan y facturación')
  const canManage = useCanManage()
  const { data: billing, error, isPending } = useBilling(canManage)

  if (!canManage || (error instanceof ApiError && error.status === 403)) {
    return (
      <p role="alert" className="text-muted-foreground">
        Solo el propietario y los administradores pueden ver el plan del negocio.
      </p>
    )
  }

  return (
    <div className="grid gap-6">
      <h1 className="text-2xl font-semibold tracking-tight">Plan y facturación</h1>
      {isPending ? (
        <Skeleton className="h-40 w-full" />
      ) : !billing ? (
        <p role="alert" className="text-muted-foreground">
          No se pudo cargar el plan. Inténtalo de nuevo.
        </p>
      ) : (
        <>
          <Card>
            <CardHeader>
              <div className="flex flex-wrap items-center gap-2">
                <CardTitle className="text-xl">{billing.plan === 'pro' ? 'Pro' : 'Free'}</CardTitle>
                <Badge variant={billing.status === 'expired' ? 'destructive' : 'secondary'}>
                  {statusLabels[billing.status]}
                </Badge>
              </div>
              <CardDescription>{summary(billing)}</CardDescription>
            </CardHeader>
          </Card>
          <UsageCard billing={billing} />
          <ComparisonCard billing={billing} />
          {!(billing.status === 'active' && billing.pro_until === null) && <PaymentCard billing={billing} />}
        </>
      )}
    </div>
  )
}

function UsageCard({ billing }: { billing: Billing }) {
  const v = useVocabulary()
  const { limits, usage } = billing
  return (
    <Card>
      <CardHeader>
        <CardTitle>Uso</CardTitle>
        <CardDescription>
          Las reservas se cuentan desde el día 1 de cada mes, hechas desde el panel o desde tu página.
        </CardDescription>
      </CardHeader>
      <CardContent className="grid gap-5">
        <Meter
          label={`${v.Resources} activ${v.courts ? 'as' : 'os'}`}
          value={usage.active_employees}
          max={limits.max_active_employees}
        />
        <Meter
          label="Reservas este mes"
          value={usage.bookings_this_month}
          max={limits.max_monthly_bookings}
        />
      </CardContent>
    </Card>
  )
}

function Meter({ label, value, max }: { label: string; value: number; max: number | null }) {
  const full = max !== null && value >= max
  return (
    <div className="grid gap-1.5">
      <div className="flex items-baseline justify-between gap-2 text-sm">
        <span className="font-medium">{label}</span>
        <span className={cn('tabular-nums', full ? 'text-destructive' : 'text-muted-foreground')}>
          {max === null ? `${value} · sin límite` : `${value} de ${max}`}
        </span>
      </div>
      {max !== null && (
        <div
          role="meter"
          aria-label={label}
          aria-valuemin={0}
          aria-valuemax={max}
          aria-valuenow={Math.min(value, max)}
          className="h-2 overflow-hidden rounded-full bg-muted"
        >
          <div
            className={cn('h-full rounded-full', full ? 'bg-destructive' : 'bg-primary')}
            style={{ width: `${Math.min(100, (value / max) * 100)}%` }}
          />
        </div>
      )}
      {full && (
        <p className="text-xs text-muted-foreground">
          Has llegado al límite del plan Free. Lo que ya tienes se mantiene; con Pro puedes añadir más.
        </p>
      )}
    </div>
  )
}

const features = (v: Vocabulary): { label: string; value: (l: Limits) => string | boolean }[] => [
  {
    label: `${v.Resources} activ${v.courts ? 'as' : 'os'}`,
    value: (l) => (l.max_active_employees === null ? 'Sin límite' : String(l.max_active_employees)),
  },
  {
    label: 'Reservas al mes',
    value: (l) => (l.max_monthly_bookings === null ? 'Sin límite' : String(l.max_monthly_bookings)),
  },
  { label: 'Cuentas para tu equipo', value: (l) => l.team_accounts },
  { label: 'Recordatorios por email', value: (l) => l.reminders },
  { label: 'Analítica de ocupación', value: (l) => l.analytics },
]

function Cell({ value }: { value: string | boolean }) {
  if (typeof value === 'string') return <>{value}</>
  return value ? (
    <>
      <Check aria-hidden="true" className="inline size-4 text-success" />
      <span className="sr-only">Incluido</span>
    </>
  ) : (
    <>
      <Minus aria-hidden="true" className="inline size-4 text-muted-foreground" />
      <span className="sr-only">No incluido</span>
    </>
  )
}

function ComparisonCard({ billing }: { billing: Billing }) {
  const v = useVocabulary()
  const price = formatMoney(billing.pro_price.amount_cents, billing.pro_price.currency)
  return (
    <Card>
      <CardHeader>
        <CardTitle>Planes</CardTitle>
      </CardHeader>
      <CardContent className="overflow-x-auto">
        <table className="w-full text-sm">
          <caption className="sr-only">Comparación de los planes Free y Pro</caption>
          <thead>
            <tr className="border-b text-left">
              <th scope="col" className="py-2 pr-4 font-medium">
                <span className="sr-only">Función</span>
              </th>
              <th scope="col" className="px-4 py-2 font-medium">
                Free <span className="block text-xs font-normal text-muted-foreground">Gratis</span>
              </th>
              <th scope="col" className="px-4 py-2 font-medium">
                Pro <span className="block text-xs font-normal text-muted-foreground">{price} al mes</span>
              </th>
            </tr>
          </thead>
          <tbody>
            {features(v).map((f) => (
              <tr key={f.label} className="border-b last:border-0">
                <th scope="row" className="py-2 pr-4 text-left font-normal">
                  {f.label}
                </th>
                <td className="px-4 py-2">
                  <Cell value={f.value(billing.free_limits)} />
                </td>
                <td className="px-4 py-2">
                  <Cell value={f.value(billing.pro_limits)} />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </CardContent>
    </Card>
  )
}

function PaymentCard({ billing }: { billing: Billing }) {
  const price = formatMoney(billing.pro_price.amount_cents, billing.pro_price.currency)
  const renewing = billing.status === 'active'
  return (
    <Card>
      <CardHeader>
        <CardTitle>{renewing ? 'Renovar Pro' : 'Pasar a Pro'}</CardTitle>
        <CardDescription>
          {price} al mes. Cuando confirmemos tu pago activaremos Pro en tu negocio; si aún te quedan días de
          prueba o de Pro, el periodo nuevo empieza cuando terminen.
        </CardDescription>
      </CardHeader>
      <CardContent>
        {billing.payment_instructions ? (
          <Alert>
            <AlertDescription className="whitespace-pre-line text-foreground">
              {billing.payment_instructions}
            </AlertDescription>
          </Alert>
        ) : (
          <p className="text-sm text-muted-foreground">
            Pronto podrás pagar desde aquí. Mientras tanto, contacta con el equipo de ReservaPro para activar
            Pro.
          </p>
        )}
      </CardContent>
    </Card>
  )
}
