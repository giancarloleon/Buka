import { CalendarDays, Clock, Download } from 'lucide-react'
import { useState } from 'react'
import { Link } from 'react-router'
import { EmptyState } from '@/components/empty-state'
import { UnlinkedNotice } from '@/components/unlinked-notice'
import { Button } from '@/components/ui/button'
import { Card, CardAction, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import { useCanManage, useIsUnlinkedEmployee, useMe, useVocabulary } from '@/features/auth/api'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { useBilling } from '@/features/billing/api'
import { useMainBranch } from '@/features/branches/api'
import { useBookings } from '@/features/bookings/api'
import { isOnLocalDate, wideRange } from '@/features/bookings/agenda'
import { StatusBadge } from '@/features/bookings/StatusBadge'
import { formatTime, todayIn } from '@/shared/lib/datetime'
import { formatMoney } from '@/shared/lib/money'
import {
  changeText,
  downloadBookingsCsv,
  pointsChange,
  relativeChange,
  useComparison,
  useDashboardSummary,
} from './api'
import { CustomersSection } from './CustomersSection'
import { DailyChart } from './DailyChart'
import { OccupancySection } from './OccupancySection'
import { type PeriodId, periodRange, periods, previousRange } from './periods'
import { RankedBars } from './RankedBars'
import { usePageTitle } from '@/shared/lib/use-page-title'

export function DashboardHome() {
  usePageTitle('Inicio')
  const { data: me } = useMe()
  const { data: branch, isPending } = useMainBranch()
  const canSeeReports = useCanManage()
  const unlinked = useIsUnlinkedEmployee()
  const firstName = me?.user.full_name.split(' ')[0]

  return (
    <div className="grid gap-6">
      <h1 className="text-2xl font-semibold tracking-tight">Hola, {firstName}</h1>
      {isPending || !branch ? (
        <p className="text-sm text-muted-foreground">Cargando…</p>
      ) : (
        <>
          {unlinked ? <UnlinkedNotice /> : <TodayPanel timezone={branch.timezone} />}
          {canSeeReports && <Reports timezone={branch.timezone} />}
        </>
      )}
    </div>
  )
}

/** Citas de hoy: lo primero que mira cualquier rol al abrir el panel. */
function TodayPanel({ timezone }: { timezone: string }) {
  const today = todayIn(timezone)
  const { data, isPending, isError } = useBookings(wideRange(today))
  // "Ahora" fijado al montar: separa las citas que quedan de las ya pasadas.
  const [now] = useState(() => new Date().toISOString())
  const todays = (data ?? []).filter((b) => isOnLocalDate(b, today) && b.status !== 'cancelled')
  const upcoming = todays.filter((b) => b.ends_at > now && b.status !== 'no_show')

  return (
    <Card>
      <CardHeader>
        <CardTitle>Hoy</CardTitle>
        <CardAction>
          <Link to="/app/agenda" className="text-sm font-medium text-primary hover:underline">
            Ver agenda
          </Link>
        </CardAction>
      </CardHeader>
      <CardContent className="grid gap-4">
        {isError && <FormAlert message="No se pudieron cargar las citas de hoy." />}
        {isPending ? (
          <p className="text-sm text-muted-foreground">Cargando…</p>
        ) : todays.length === 0 ? (
          <EmptyState
            icon={CalendarDays}
            title="Hoy no hay citas"
            description="Comparte tu página de reservas o crea una desde la agenda."
          />
        ) : (
          <>
            <p className="text-sm text-muted-foreground">
              {todays.length} {todays.length === 1 ? 'cita' : 'citas'} hoy · {upcoming.length} por atender
            </p>
            {upcoming.length === 0 ? (
              <p className="text-sm">No quedan más citas por hoy.</p>
            ) : (
              <ul className="divide-y rounded-lg border">
                {upcoming.slice(0, 6).map((b) => (
                  <li key={b.id} className="flex flex-wrap items-center gap-x-4 gap-y-1 px-3 py-2 text-sm">
                    <span className="inline-flex w-14 items-center gap-1 font-medium tabular-nums">
                      <Clock aria-hidden="true" className="size-3.5 text-muted-foreground" />
                      {formatTime(b.starts_at, b.timezone)}
                    </span>
                    <span className="min-w-0 flex-1 truncate">
                      <span className="font-medium">{b.customer_name}</span>
                      <span className="text-muted-foreground">
                        {' '}
                        · {b.service_name} · {b.employee_name}
                      </span>
                    </span>
                    <StatusBadge status={b.status} />
                  </li>
                ))}
              </ul>
            )}
          </>
        )}
      </CardContent>
    </Card>
  )
}

/** "1 cancelada", "3 canceladas". */
function count(n: number, singular: string, plural: string): string {
  return `${n} ${n === 1 ? singular : plural}`
}

function percent(part: number, total: number): string {
  return total === 0 ? '—' : `${Math.round((part / total) * 100)} %`
}

/** Indicadores del periodo: solo propietario y administradores (incluyen ingresos). */
function Reports({ timezone }: { timezone: string }) {
  const v = useVocabulary()
  const [period, setPeriod] = useState<PeriodId>('this_week')
  const today = todayIn(timezone)
  const range = periodRange(period, today)
  const previous = previousRange(period, today)
  const { data, isPending, isError } = useDashboardSummary(range, true)
  // Comparación y exportación: solo en Pro (el backend lo exige igualmente).
  const { data: billing } = useBilling()
  const pro = billing?.limits.analytics === true
  const { data: cmp } = useComparison(range, previous, pro)
  const [exporting, setExporting] = useState(false)
  const [exportError, setExportError] = useState(false)

  async function exportCsv() {
    setExporting(true)
    setExportError(false)
    try {
      await downloadBookingsCsv(range)
    } catch {
      setExportError(true)
    } finally {
      setExporting(false)
    }
  }

  /** Texto de comparación de una tarjeta, o nada si no hay comparación (Free o cargando). */
  const vs = (change: (c: NonNullable<typeof cmp>) => number | null, unit: '%' | 'pts') =>
    cmp ? changeText(change(cmp), unit, previous.label) : undefined

  return (
    <section aria-labelledby="reports-title" className="grid gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2 id="reports-title" className="text-lg font-semibold">
          Indicadores
        </h2>
        <div className="flex flex-wrap items-center gap-2">
          <div
            role="radiogroup"
            aria-label="Periodo"
            className="flex flex-wrap gap-1 rounded-lg border bg-background p-1"
          >
            {periods.map((p) => (
              <button
                key={p.id}
                type="button"
                role="radio"
                aria-checked={period === p.id}
                onClick={() => setPeriod(p.id)}
                className={
                  period === p.id
                    ? 'rounded-md bg-primary px-2.5 py-1 text-sm font-medium text-primary-foreground'
                    : 'rounded-md px-2.5 py-1 text-sm text-muted-foreground hover:bg-accent hover:text-foreground'
                }
              >
                {p.label}
              </button>
            ))}
          </div>
          {pro && (
            <Button variant="outline" size="sm" onClick={() => void exportCsv()} disabled={exporting}>
              <Download aria-hidden="true" />
              {exporting ? 'Exportando…' : 'Exportar CSV'}
            </Button>
          )}
        </div>
      </div>

      {exportError && <FormAlert message="No se pudo exportar el CSV. Inténtalo de nuevo." />}
      {isError && <FormAlert message="No se pudieron cargar los indicadores." />}
      {isPending || !data ? (
        <p className="text-sm text-muted-foreground">Cargando indicadores…</p>
      ) : (
        <>
          <dl className="grid grid-cols-2 gap-3 lg:grid-cols-3">
            {[
              {
                label: 'Reservas',
                value: String(data.totals.bookings - data.totals.cancelled),
                hint: count(data.totals.cancelled, 'cancelada', 'canceladas'),
                change: vs(
                  (c) =>
                    relativeChange(
                      c.current.totals.bookings - c.current.totals.cancelled,
                      c.previous.totals.bookings - c.previous.totals.cancelled,
                    ),
                  '%',
                ),
              },
              {
                label: 'Ingresos realizados',
                value: formatMoney(data.totals.revenue_completed_cents, data.currency),
                hint: count(data.totals.completed, 'completada', 'completadas'),
                change: vs(
                  (c) =>
                    relativeChange(
                      c.current.totals.revenue_completed_cents,
                      c.previous.totals.revenue_completed_cents,
                    ),
                  '%',
                ),
              },
              {
                label: 'Ingresos previstos',
                value: formatMoney(data.totals.revenue_expected_cents, data.currency),
                hint: `${data.totals.pending + data.totals.confirmed} por realizar`,
                change: undefined,
              },
              {
                label: 'Cancelaciones',
                value: percent(data.totals.cancelled, data.totals.bookings),
                hint: 'del total de reservas',
                change: vs(
                  (c) =>
                    pointsChange(
                      [c.current.totals.cancelled, c.current.totals.bookings],
                      [c.previous.totals.cancelled, c.previous.totals.bookings],
                    ),
                  'pts',
                ),
              },
              {
                label: 'No se presentaron',
                value: percent(data.totals.no_show, data.totals.completed + data.totals.no_show),
                hint: `${data.totals.no_show} de las citas ya pasadas`,
                change: vs(
                  (c) =>
                    pointsChange(
                      [c.current.totals.no_show, c.current.totals.completed + c.current.totals.no_show],
                      [c.previous.totals.no_show, c.previous.totals.completed + c.previous.totals.no_show],
                    ),
                  'pts',
                ),
              },
              {
                label: 'Clientes nuevos',
                value: String(data.totals.new_customers),
                hint: 'en el periodo',
                change: vs(
                  (c) => relativeChange(c.current.totals.new_customers, c.previous.totals.new_customers),
                  '%',
                ),
              },
            ].map((tile) => (
              <div key={tile.label} className="grid gap-0.5 rounded-xl border bg-card p-4">
                <dt className="text-sm text-muted-foreground">{tile.label}</dt>
                <dd className="text-2xl font-semibold tabular-nums">{tile.value}</dd>
                <dd className="text-xs text-muted-foreground">{tile.hint}</dd>
                {tile.change && <dd className="text-xs text-muted-foreground">{tile.change}</dd>}
              </div>
            ))}
          </dl>

          <Card>
            <CardHeader>
              <CardTitle>Reservas por día</CardTitle>
            </CardHeader>
            <CardContent>
              <DailyChart days={data.by_day} currency={data.currency} />
            </CardContent>
          </Card>

          <div className="grid gap-4 md:grid-cols-2">
            <Card>
              <CardContent>
                <RankedBars
                  title={v.topServices}
                  items={data.by_service}
                  currency={data.currency}
                  empty="Sin reservas en el periodo."
                />
              </CardContent>
            </Card>
            <Card>
              <CardContent>
                <RankedBars
                  title={v.byResource}
                  items={data.by_employee}
                  currency={data.currency}
                  empty="Sin reservas en el periodo."
                />
              </CardContent>
            </Card>
          </div>

          <OccupancySection range={range} previous={previous} />
          <CustomersSection range={range} />
        </>
      )}
    </section>
  )
}
