import { ArrowLeft, Plus, Repeat } from 'lucide-react'
import { useState } from 'react'
import { Link } from 'react-router'
import { toast } from 'sonner'
import { ConfirmDialog } from '@/components/confirm-dialog'
import { EmptyState } from '@/components/empty-state'
import { ListSkeleton } from '@/components/list-skeleton'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { useVocabulary } from '@/features/auth/api'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { useMainBranch } from '@/features/branches/api'
import { ApiError } from '@/shared/api/client'
import { formatDateTime, todayIn } from '@/shared/lib/datetime'
import { usePageTitle } from '@/shared/lib/use-page-title'
import { type Series, useCancelSeries, useSeries } from '../api'
import { NewSeriesDialog } from '../NewSeriesDialog'

function weekdayOf(date: string) {
  return new Intl.DateTimeFormat('es', { weekday: 'long', timeZone: 'UTC' }).format(
    new Date(`${date}T12:00:00Z`),
  )
}

/** Reservas fijas: equipos o clientes habituales que reservan la misma hora cada semana. */
export function SeriesPage() {
  usePageTitle('Reservas fijas')
  const v = useVocabulary()
  const { data: branch } = useMainBranch()
  const { data: series, isPending, isError } = useSeries()
  const cancel = useCancelSeries()
  const [creating, setCreating] = useState(false)
  const [toCancel, setToCancel] = useState<Series | null>(null)
  const timezone = branch?.timezone ?? 'UTC'

  const confirmCancel = async () => {
    if (!toCancel) return
    try {
      const { cancelled } = await cancel.mutateAsync(toCancel.id)
      toast.success(
        cancelled === 1
          ? 'Reserva fija cancelada: 1 fecha anulada'
          : `Reserva fija cancelada: ${cancelled} fechas anuladas`,
      )
    } catch (error) {
      toast.error(error instanceof ApiError ? error.message : 'No se pudo cancelar')
    } finally {
      setToCancel(null)
    }
  }

  return (
    <div className="grid gap-6">
      <div>
        <Link
          to="/app/agenda"
          className="inline-flex items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
        >
          <ArrowLeft aria-hidden="true" className="size-4" />
          Agenda
        </Link>
        <div className="mt-1 flex flex-wrap items-end justify-between gap-3">
          <div>
            <h1 className="text-2xl font-semibold tracking-tight">Reservas fijas</h1>
            <p className="text-sm text-muted-foreground">
              La misma hora cada semana. Cada fecha es una reserva normal: puedes cambiarla o cancelarla sola
              desde la agenda.
            </p>
          </div>
          <Button onClick={() => setCreating(true)} disabled={!branch}>
            <Plus aria-hidden="true" />
            Nueva reserva fija
          </Button>
        </div>
      </div>

      {isPending && <ListSkeleton label="Cargando reservas fijas" />}
      {isError && <FormAlert message="No se pudieron cargar las reservas fijas." />}
      {series?.length === 0 && (
        <EmptyState
          icon={Repeat}
          title="Aún no hay reservas fijas"
          description="Útil para equipos o clientes que vienen siempre el mismo día a la misma hora."
        />
      )}

      {series && series.length > 0 && (
        <ul className="grid gap-3">
          {series.map((s) => {
            const active = s.cancelled_at === null && s.upcoming > 0
            return (
              <li key={s.id} className="flex flex-wrap items-start gap-3 rounded-xl border bg-card p-4">
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <h2 className="font-medium">{s.customer_name}</h2>
                    {s.cancelled_at ? (
                      <Badge variant="secondary">Cancelada</Badge>
                    ) : s.upcoming === 0 ? (
                      <Badge variant="secondary">Terminada</Badge>
                    ) : null}
                  </div>
                  <p className="text-sm text-muted-foreground">
                    Cada {weekdayOf(s.first_date)} a las {s.start_time} · {s.service_name} {v.joiner}{' '}
                    {s.employee_name} · {s.weeks} semanas
                  </p>
                  {active && s.next_starts_at && (
                    <p className="text-sm">
                      Próxima: {formatDateTime(s.next_starts_at, timezone)} · quedan {s.upcoming}
                    </p>
                  )}
                </div>
                {active && (
                  <Button variant="outline" size="sm" onClick={() => setToCancel(s)}>
                    Cancelar serie
                  </Button>
                )}
              </li>
            )
          })}
        </ul>
      )}

      {branch && <NewSeriesDialog open={creating} onOpenChange={setCreating} today={todayIn(timezone)} />}
      <ConfirmDialog
        open={toCancel !== null}
        onOpenChange={(open) => !open && setToCancel(null)}
        title={`¿Cancelar la reserva fija de ${toCancel?.customer_name ?? ''}?`}
        description={`Se anularán las ${toCancel?.upcoming ?? 0} fechas que quedan y se avisará al cliente con un solo correo. Las fechas pasadas no cambian.`}
        confirmLabel="Cancelar serie"
        pendingLabel="Cancelando…"
        pending={cancel.isPending}
        onConfirm={confirmCancel}
      />
    </div>
  )
}
