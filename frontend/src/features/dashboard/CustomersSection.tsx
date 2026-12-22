import { Link } from 'react-router'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { useBilling } from '@/features/billing/api'
import { formatMoney } from '@/shared/lib/money'
import { type Channel, type CustomersReport, useCustomersReport } from './api'
import { ProOnlyCard } from './ProOnlyCard'

const CHANNEL_LABELS: Record<Channel, string> = {
  online: 'Online',
  panel: 'Desde el panel',
  recurring: 'Reservas fijas',
}

function percent(part: number, total: number): string {
  return total === 0 ? '—' : `${Math.round((part / total) * 100)} %`
}

/** «10 % canceladas · 5 % no se presentaron · 160,00 PEN». Sin citas pasadas, no hay % de no presentados. */
function channelCaption(c: CustomersReport['channels'][number], currency: string): string {
  const parts = [`${percent(c.cancelled, c.bookings)} canceladas`]
  if (c.completed + c.no_show > 0)
    parts.push(`${percent(c.no_show, c.completed + c.no_show)} no se presentaron`)
  parts.push(formatMoney(c.revenue_cents, currency))
  return parts.join(' · ')
}

/**
 * Clientes y canal del periodo (F8.2, plan Pro): quién repite, los mejores
 * clientes y por dónde llegan las reservas. En Free, una invitación a pasar a Pro.
 */
export function CustomersSection({ range }: { range: { from: string; to: string } }) {
  const { data: billing } = useBilling()
  const allowed = billing?.limits.analytics === true
  const { data, isPending, isError } = useCustomersReport(range, allowed)

  if (!billing) return null
  if (!allowed) {
    return (
      <ProOnlyCard
        title="Clientes y canales"
        description="Mira quién repite, tus mejores clientes y si reservan online o en el local."
      />
    )
  }

  return (
    <Card>
      <CardHeader>
        <CardTitle>Clientes y canales</CardTitle>
        <CardDescription>Reservas del periodo según la fecha de la cita.</CardDescription>
      </CardHeader>
      <CardContent>
        {isError && <FormAlert message="No se pudieron cargar los clientes." />}
        {isPending || !data ? (
          <p className="text-sm text-muted-foreground">Cargando clientes…</p>
        ) : (
          <CustomersBody data={data} />
        )}
      </CardContent>
    </Card>
  )
}

function CustomersBody({ data }: { data: CustomersReport }) {
  const { active, returning } = data.customers
  const totalBookings = data.channels.reduce((sum, c) => sum + c.bookings, 0)
  return (
    <div className="grid gap-6 md:grid-cols-2">
      <div className="grid content-start gap-6">
        <dl className="grid grid-cols-3 gap-3">
          {[
            { label: 'Con reservas', value: String(active), hint: 'clientes en el periodo' },
            {
              label: 'Primera vez',
              value: String(data.customers.new),
              hint: percent(data.customers.new, active),
            },
            { label: 'Repiten', value: String(returning), hint: percent(returning, active) },
          ].map((tile) => (
            <div key={tile.label} className="grid gap-0.5">
              <dt className="text-sm text-muted-foreground">{tile.label}</dt>
              <dd className="text-2xl font-semibold tabular-nums">{tile.value}</dd>
              <dd className="text-xs text-muted-foreground">{tile.hint}</dd>
            </div>
          ))}
        </dl>

        <section aria-label="Reservas por canal" className="grid gap-3">
          <h3 className="text-sm font-semibold">Por canal</h3>
          <ul className="grid gap-3">
            {data.channels.map((c) => (
              <li key={c.channel} className="grid gap-1">
                <div className="flex justify-between gap-3 text-sm">
                  <span>{CHANNEL_LABELS[c.channel]}</span>
                  <span className="shrink-0 font-medium tabular-nums">
                    {c.bookings} {c.bookings === 1 ? 'reserva' : 'reservas'}
                  </span>
                </div>
                <div className="h-2 rounded-full bg-muted" aria-hidden="true">
                  <div
                    className="h-2 rounded-full bg-primary"
                    style={{ width: `${totalBookings === 0 ? 0 : (c.bookings / totalBookings) * 100}%` }}
                  />
                </div>
                <p className="text-xs text-muted-foreground tabular-nums">
                  {channelCaption(c, data.currency)}
                </p>
              </li>
            ))}
          </ul>
        </section>
      </div>

      <section aria-label="Mejores clientes" className="grid content-start gap-3">
        <h3 className="text-sm font-semibold">Mejores clientes</h3>
        {data.top_customers.length === 0 ? (
          <p className="text-sm text-muted-foreground">Sin reservas en el periodo.</p>
        ) : (
          <ol className="divide-y rounded-lg border">
            {data.top_customers.map((c) => (
              <li key={c.id} className="flex items-center gap-3 px-3 py-2 text-sm">
                <Link
                  to={`/app/customers/${c.id}`}
                  className="min-w-0 flex-1 truncate font-medium underline-offset-4 hover:underline"
                >
                  {c.name}
                </Link>
                {c.no_shows > 0 && (
                  <span className="shrink-0 text-xs text-muted-foreground">{c.no_shows} sin presentarse</span>
                )}
                <span className="w-20 shrink-0 text-right tabular-nums">
                  {c.bookings} {c.bookings === 1 ? 'reserva' : 'reservas'}
                </span>
                <span className="w-24 shrink-0 text-right text-muted-foreground tabular-nums">
                  {formatMoney(c.revenue_cents, data.currency)}
                </span>
              </li>
            ))}
          </ol>
        )}
      </section>
    </div>
  )
}
