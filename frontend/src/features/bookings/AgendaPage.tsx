import { CalendarDays, ChevronLeft, ChevronRight, Plus, Repeat } from 'lucide-react'
import { useState } from 'react'
import { EmptyState } from '@/components/empty-state'
import { UnlinkedNotice } from '@/components/unlinked-notice'
import { useIsUnlinkedEmployee } from '@/features/auth/api'
import { Link } from 'react-router'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { useMainBranch } from '@/features/branches/api'
import { addDays, todayIn } from '@/shared/lib/datetime'
import { type Booking, useBookings } from './api'
import { groupByEmployee, isOnLocalDate, wideRange } from './agenda'
import { CancelBookingDialog, RescheduleDialog } from './BookingActionsDialogs'
import { BookingRow } from './BookingRow'
import { NewBookingDialog } from './NewBookingDialog'
import { usePageTitle } from '@/shared/lib/use-page-title'
import { ListSkeleton } from '@/components/list-skeleton'

function formatLongDate(date: string): string {
  return new Intl.DateTimeFormat('es', {
    weekday: 'long',
    day: 'numeric',
    month: 'long',
    timeZone: 'UTC',
  }).format(new Date(`${date}T12:00:00Z`))
}

/** Agenda del día por empleado. La vista de calendario completa llega en la F3.6. */
export function AgendaPage() {
  usePageTitle('Agenda')
  const { data: branch, isPending } = useMainBranch()
  const unlinked = useIsUnlinkedEmployee()
  if (unlinked) return <UnlinkedNotice />
  // "Hoy" depende de la zona de la sucursal: no se calcula hasta conocerla.
  if (isPending || !branch) return <p className="text-sm text-muted-foreground">Cargando…</p>
  return <Agenda timezone={branch.timezone} />
}

function Agenda({ timezone }: { timezone: string }) {
  const [date, setDate] = useState(() => todayIn(timezone))
  const [creating, setCreating] = useState(false)
  const [rescheduling, setRescheduling] = useState<Booking | null>(null)
  const [cancelling, setCancelling] = useState<Booking | null>(null)

  const { data, isPending, isError } = useBookings(wideRange(date))
  const groups = groupByEmployee((data ?? []).filter((b) => isOnLocalDate(b, date)))
  const today = todayIn(timezone)

  return (
    <div className="grid gap-6">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">Agenda</h1>
          <p className="text-sm text-muted-foreground first-letter:uppercase">{formatLongDate(date)}</p>
        </div>
        <div className="flex flex-wrap gap-2">
          <Button variant="outline" asChild>
            <Link to="/app/agenda/fijas">
              <Repeat aria-hidden="true" />
              Reservas fijas
            </Link>
          </Button>
          <Button onClick={() => setCreating(true)}>
            <Plus aria-hidden="true" />
            Nueva reserva
          </Button>
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-2">
        <Button
          variant="outline"
          size="icon"
          aria-label="Día anterior"
          onClick={() => setDate(addDays(date, -1))}
        >
          <ChevronLeft aria-hidden="true" />
        </Button>
        <Button variant="outline" onClick={() => setDate(today)} disabled={date === today}>
          Hoy
        </Button>
        <Button
          variant="outline"
          size="icon"
          aria-label="Día siguiente"
          onClick={() => setDate(addDays(date, 1))}
        >
          <ChevronRight aria-hidden="true" />
        </Button>
        <Input
          type="date"
          aria-label="Ir a la fecha"
          className="w-44"
          value={date}
          onChange={(e) => e.target.value && setDate(e.target.value)}
        />
      </div>

      {isPending && <ListSkeleton label="Cargando reservas" />}
      {isError && <FormAlert message="No se pudieron cargar las reservas." />}
      {data && groups.length === 0 && (
        <EmptyState
          icon={CalendarDays}
          title="Sin reservas este día"
          description="Las reservas que crees aquí o que hagan tus clientes aparecerán en la agenda."
          action={
            <Button variant="outline" onClick={() => setCreating(true)}>
              Crear reserva
            </Button>
          }
        />
      )}

      {groups.map((group) => (
        <section key={group.employeeId} aria-labelledby={`agenda-${group.employeeId}`} className="grid gap-2">
          <h2 id={`agenda-${group.employeeId}`} className="text-sm font-semibold text-muted-foreground">
            {group.name} · {group.items.filter((b) => b.status !== 'cancelled').length} reservas
          </h2>
          <ul className="divide-y rounded-xl border bg-card">
            {group.items.map((b) => (
              <BookingRow key={b.id} booking={b} onReschedule={setRescheduling} onCancel={setCancelling} />
            ))}
          </ul>
        </section>
      ))}

      <NewBookingDialog open={creating} onOpenChange={setCreating} date={date} />
      <RescheduleDialog booking={rescheduling} onClose={() => setRescheduling(null)} />
      <CancelBookingDialog booking={cancelling} onClose={() => setCancelling(null)} />
    </div>
  )
}
