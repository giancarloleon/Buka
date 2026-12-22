import { useState } from 'react'
import { Link, useParams, useSearchParams } from 'react-router'
import { ConfirmDialog } from '@/components/confirm-dialog'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Label } from '@/components/ui/label'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { statusLabels } from '@/features/bookings/api'
import { StatusBadge } from '@/features/bookings/StatusBadge'
import { ApiError } from '@/shared/api/client'
import { formatDateTime, todayIn } from '@/shared/lib/datetime'
import { formatMoney } from '@/shared/lib/money'
import {
  type PublicBooking,
  type PublicProfile,
  useCancelPublicBooking,
  usePublicBooking,
  usePublicProfile,
  useReschedulePublicBooking,
} from './api'
import { vocabularyFor } from '@/shared/lib/vocabulary'
import { DayTimePicker } from './DayTimePicker'
import { PublicLayout } from './PublicLayout'

/** Página del enlace "gestionar mi reserva": ver, cambiar la hora y cancelar sin cuenta. */
export function ManageBookingPage() {
  const { slug = '', id = '' } = useParams()
  const [params] = useSearchParams()
  const token = params.get('token') ?? ''
  const { data: booking, isPending, isError } = usePublicBooking(slug, id, token)
  const { data: profile } = usePublicProfile(slug)
  const v = vocabularyFor(profile?.business.business_type)
  const cancel = useCancelPublicBooking(slug, id)
  const [confirming, setConfirming] = useState(false)
  const [rescheduling, setRescheduling] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [notice, setNotice] = useState<string | null>(null)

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
  const hasDeadline = booking.changes_until !== null && booking.changes_until !== booking.starts_at

  const onCancel = async () => {
    setError(null)
    setNotice(null)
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
        <FormAlert tone="success" message={notice} />
        {booking.status === 'cancelled' && (
          <FormAlert tone="success" message="La reserva está cancelada. La hora ha quedado libre." />
        )}
        <dl className="grid gap-2 rounded-xl border bg-card p-4 text-sm">
          <div className="flex justify-between gap-4">
            <dt className="text-muted-foreground">{v.Service}</dt>
            <dd className="font-medium">{booking.service_name}</dd>
          </div>
          <div className="flex justify-between gap-4">
            <dt className="text-muted-foreground">{v.whoStep}</dt>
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

        {active && (booking.can_cancel || booking.can_reschedule) && hasDeadline && booking.changes_until && (
          <p className="text-sm text-muted-foreground">
            Puedes cambiarla o cancelarla online hasta el{' '}
            {formatDateTime(booking.changes_until, booking.timezone)}.
          </p>
        )}
        {active && !booking.can_cancel && (
          <p className="text-sm text-muted-foreground">
            Ya no se puede cambiar ni cancelar online.{' '}
            {profile?.business.phone
              ? `Llama al negocio: ${profile.business.phone}.`
              : 'Contacta con el negocio.'}
          </p>
        )}

        {rescheduling && profile ? (
          <RescheduleForm
            slug={slug}
            token={token}
            booking={booking}
            profile={profile}
            onDone={(updated) => {
              setRescheduling(false)
              setError(null)
              setNotice(
                updated.status === 'pending'
                  ? 'Hemos recibido tu cambio. El negocio tiene que confirmarlo; te avisaremos por email.'
                  : `Listo: tu nueva cita es el ${formatDateTime(updated.starts_at, updated.timezone)}.`,
              )
            }}
            onClose={() => setRescheduling(false)}
          />
        ) : (
          <div className="flex flex-wrap gap-2">
            {booking.can_reschedule && (
              <Button
                onClick={() => {
                  setNotice(null)
                  setRescheduling(true)
                }}
                disabled={!profile}
              >
                Cambiar fecha u hora
              </Button>
            )}
            {booking.can_cancel && (
              <Button variant="outline" onClick={() => setConfirming(true)}>
                Cancelar reserva
              </Button>
            )}
          </div>
        )}
        {active && booking.can_cancel && !booking.can_reschedule && booking.reschedules_left === 0 && (
          <p className="text-sm text-muted-foreground">Esta cita ya no admite más cambios de hora online.</p>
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

type RescheduleFormProps = {
  slug: string
  token: string
  booking: PublicBooking
  profile: PublicProfile
  onDone: (booking: PublicBooking) => void
  onClose: () => void
}

function RescheduleForm({ slug, token, booking, profile, onDone, onClose }: RescheduleFormProps) {
  const reschedule = useReschedulePublicBooking(slug, booking.id)
  const { business } = profile
  const v = vocabularyFor(business.business_type)
  // Si el servicio lo hacen varios, se puede aceptar a cualquiera para ver más horas.
  const others = (profile.services.find((s) => s.id === booking.service_id)?.employee_ids.length ?? 0) > 1
  const [sameEmployee, setSameEmployee] = useState(true)
  const [date, setDate] = useState(() => todayIn(business.timezone))
  const [time, setTime] = useState('')
  const [error, setError] = useState<string | null>(null)

  const onConfirm = async () => {
    setError(null)
    try {
      onDone(
        await reschedule.mutateAsync({
          token,
          starts_at: `${date}T${time}`,
          ...(sameEmployee ? { employee_id: booking.employee_id } : {}),
        }),
      )
    } catch (err) {
      if (err instanceof ApiError && err.fields.some((f) => f.field === 'starts_at')) {
        // Esa hora se acaba de ocupar o ya no se ofrece: elegir otra.
        setTime('')
      }
      setError(err instanceof ApiError ? err.message : 'No se pudo cambiar la hora')
    }
  }

  return (
    <section aria-labelledby="reschedule-title" className="grid gap-4 rounded-xl border p-4">
      <div>
        <h3 id="reschedule-title" className="font-semibold">
          Elige la nueva fecha y hora
        </h3>
        {booking.reschedules_left === 1 && (
          <p className="text-sm text-muted-foreground">Solo puedes hacer este cambio una vez más.</p>
        )}
      </div>
      {others && (
        <div className="flex items-center gap-2">
          <Checkbox
            id="same-employee"
            checked={sameEmployee}
            onCheckedChange={(on) => {
              setSameEmployee(on === true)
              setTime('')
            }}
          />
          <Label htmlFor="same-employee">
            {v.courts ? 'En' : 'Con'} {booking.employee_name}
          </Label>
        </div>
      )}
      <DayTimePicker
        slug={slug}
        timezone={business.timezone}
        maxDays={business.max_advance_days}
        serviceId={booking.service_id}
        employeeId={sameEmployee ? booking.employee_id : ''}
        date={date}
        time={time}
        onDate={(d) => {
          setDate(d)
          setTime('')
        }}
        onTime={setTime}
      />
      <FormAlert message={error} />
      <div className="flex flex-wrap justify-end gap-2">
        <Button variant="ghost" onClick={onClose}>
          Volver
        </Button>
        <Button disabled={!time || reschedule.isPending} onClick={onConfirm}>
          {reschedule.isPending ? 'Cambiando…' : 'Confirmar cambio'}
        </Button>
      </div>
    </section>
  )
}
