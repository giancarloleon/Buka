import { CalendarClock, Check, CircleSlash, X } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { ApiError } from '@/shared/api/client'
import { formatDateTime, formatTime } from '@/shared/lib/datetime'
import { formatMoney } from '@/shared/lib/money'
import { type Booking, availableActions, useChangeBookingStatus } from './api'
import { Badge } from '@/components/ui/badge'
import { StatusBadge } from './StatusBadge'

type Props = {
  booking: Booking
  /** En la agenda basta la hora; en el historial se muestra también la fecha. */
  showDate?: boolean
  /** Qué mostrar como persona: el cliente (agenda) o el empleado (historial del cliente). */
  person?: 'customer' | 'employee'
  onReschedule: (b: Booking) => void
  onCancel: (b: Booking) => void
}

export function BookingRow({
  booking: b,
  showDate = false,
  person = 'customer',
  onReschedule,
  onCancel,
}: Props) {
  const change = useChangeBookingStatus()
  const actions = availableActions(b)

  const setStatus = async (status: 'confirmed' | 'completed' | 'no_show', message: string) => {
    try {
      await change.mutateAsync({ id: b.id, status })
      toast.success(message)
    } catch (err) {
      toast.error(err instanceof ApiError ? err.message : 'No se pudo actualizar la reserva')
    }
  }

  const when = showDate
    ? formatDateTime(b.starts_at, b.timezone)
    : `${formatTime(b.starts_at, b.timezone)} – ${formatTime(b.ends_at, b.timezone)}`

  return (
    <li className="flex flex-wrap items-center gap-x-4 gap-y-2 px-4 py-3">
      <span className="w-28 shrink-0 font-medium tabular-nums">{when}</span>
      <div className="min-w-0 flex-1">
        <p className="truncate font-medium">{person === 'customer' ? b.customer_name : b.employee_name}</p>
        <p className="truncate text-sm text-muted-foreground">
          {b.service_name} · {formatMoney(b.price_cents, b.currency)}
          {person === 'customer' && b.customer_phone && ` · ${b.customer_phone}`}
        </p>
        {b.notes && <p className="truncate text-xs text-muted-foreground">{b.notes}</p>}
        {b.cancellation_reason && (
          <p className="truncate text-xs text-muted-foreground">Motivo: {b.cancellation_reason}</p>
        )}
      </div>
      {b.series_id && (
        <Badge variant="outline" title="Reserva fija semanal">
          Fija
        </Badge>
      )}
      <StatusBadge status={b.status} />
      <div className="flex flex-wrap gap-1">
        {actions.confirm && (
          <Button size="sm" variant="outline" onClick={() => setStatus('confirmed', 'Reserva confirmada')}>
            <Check aria-hidden="true" />
            Confirmar
          </Button>
        )}
        {actions.complete && (
          <Button
            size="sm"
            variant="outline"
            onClick={() => setStatus('completed', 'Marcada como completada')}
          >
            <Check aria-hidden="true" />
            Completada
          </Button>
        )}
        {actions.noShow && (
          <Button
            size="sm"
            variant="ghost"
            onClick={() => setStatus('no_show', 'Marcada como no presentada')}
          >
            <CircleSlash aria-hidden="true" />
            No vino
          </Button>
        )}
        {actions.reschedule && (
          <Button
            size="icon-sm"
            variant="ghost"
            aria-label={`Reprogramar reserva de ${b.customer_name}`}
            onClick={() => onReschedule(b)}
          >
            <CalendarClock aria-hidden="true" />
          </Button>
        )}
        {actions.cancel && (
          <Button
            size="icon-sm"
            variant="ghost"
            aria-label={`Cancelar reserva de ${b.customer_name}`}
            onClick={() => onCancel(b)}
          >
            <X aria-hidden="true" />
          </Button>
        )}
      </div>
    </li>
  )
}
