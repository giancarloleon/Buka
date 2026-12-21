import { useState } from 'react'
import { Link, useParams, useSearchParams } from 'react-router'
import { ConfirmDialog } from '@/components/confirm-dialog'
import { Button } from '@/components/ui/button'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { statusLabels } from '@/features/bookings/api'
import { StatusBadge } from '@/features/bookings/StatusBadge'
import { ApiError } from '@/shared/api/client'
import { formatDateTime } from '@/shared/lib/datetime'
import { formatMoney } from '@/shared/lib/money'
import { useCancelPublicBooking, usePublicBooking } from './api'
import { PublicLayout } from './PublicLayout'

/** Página del enlace "gestionar mi reserva": ver y cancelar sin cuenta. */
export function ManageBookingPage() {
  const { slug = '', id = '' } = useParams()
  const [params] = useSearchParams()
  const token = params.get('token') ?? ''
  const { data: booking, isPending, isError } = usePublicBooking(slug, id, token)
  const cancel = useCancelPublicBooking(slug, id)
  const [confirming, setConfirming] = useState(false)
  const [error, setError] = useState<string | null>(null)
  // Fijado al abrir: si la cita ya empezó, no se ofrece cancelar.
  const [now] = useState(() => Date.now())

  if (!token || isError) {
    return (
      <PublicLayout title="Reserva no encontrada">
        <FormAlert message="El enlace no es válido. Usa el enlace completo que recibiste al reservar." />
      </PublicLayout>
    )
  }
  if (isPending || !booking) {
    return (
      <PublicLayout title="Tu reserva">
        <p className="text-sm text-muted-foreground">Cargando…</p>
      </PublicLayout>
    )
  }

  const active = booking.status === 'pending' || booking.status === 'confirmed'
  const canCancel = active && new Date(booking.starts_at).getTime() > now

  const onCancel = async () => {
    setError(null)
    try {
      await cancel.mutateAsync(token)
    } catch (err) {
      setError(err instanceof ApiError ? err.message : 'No se pudo cancelar la reserva')
    } finally {
      setConfirming(false)
    }
  }

  return (
    <PublicLayout title={booking.business_name} subtitle={`Reserva de ${booking.customer_name}`}>
      <section aria-labelledby="booking-title" className="grid gap-4">
        <div className="flex items-center justify-between gap-3">
          <h2 id="booking-title" className="text-lg font-semibold">
            Tu reserva
          </h2>
          <StatusBadge status={booking.status} />
        </div>
        <FormAlert message={error} />
        {booking.status === 'cancelled' && (
          <FormAlert tone="success" message="La reserva está cancelada. La hora ha quedado libre." />
        )}
        <dl className="grid gap-2 rounded-xl border bg-card p-4 text-sm">
          <div className="flex justify-between gap-4">
            <dt className="text-muted-foreground">Servicio</dt>
            <dd className="font-medium">{booking.service_name}</dd>
          </div>
          <div className="flex justify-between gap-4">
            <dt className="text-muted-foreground">Profesional</dt>
            <dd className="font-medium">{booking.employee_name}</dd>
          </div>
          <div className="flex justify-between gap-4">
            <dt className="text-muted-foreground">Cuándo</dt>
            <dd className="font-medium">{formatDateTime(booking.starts_at, booking.timezone)}</dd>
          </div>
          <div className="flex justify-between gap-4">
            <dt className="text-muted-foreground">Precio</dt>
            <dd className="font-medium">{formatMoney(booking.price_cents, booking.currency)}</dd>
          </div>
          <div className="flex justify-between gap-4">
            <dt className="text-muted-foreground">Estado</dt>
            <dd className="font-medium">{statusLabels[booking.status]}</dd>
          </div>
        </dl>
        {canCancel && (
          <Button variant="outline" onClick={() => setConfirming(true)}>
            Cancelar reserva
          </Button>
        )}
        <Link to={`/b/${slug}`} className="text-sm font-medium text-primary hover:underline">
          Hacer otra reserva
        </Link>
      </section>
      <ConfirmDialog
        open={confirming}
        onOpenChange={setConfirming}
        title="¿Cancelar tu reserva?"
        description="La hora quedará libre para otros clientes."
        confirmLabel="Cancelar reserva"
        pendingLabel="Cancelando…"
        pending={cancel.isPending}
        onConfirm={onCancel}
      />
    </PublicLayout>
  )
}
