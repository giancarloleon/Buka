import { useState } from 'react'
import { toast } from 'sonner'
import { FormField } from '@/components/form-field'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Textarea } from '@/components/ui/textarea'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { ApiError } from '@/shared/api/client'
import { formatDateTime, todayIn } from '@/shared/lib/datetime'
import { type Booking, useChangeBookingStatus, useRescheduleBooking } from './api'
import { SlotPicker } from './SlotPicker'

type DialogProps = { booking: Booking | null; onClose: () => void }

export function RescheduleDialog({ booking, onClose }: DialogProps) {
  return (
    <Dialog open={booking !== null} onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="max-h-[92svh] overflow-y-auto sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Reprogramar reserva</DialogTitle>
          {booking && (
            <DialogDescription>
              {booking.customer_name} · {booking.service_name} · ahora{' '}
              {formatDateTime(booking.starts_at, booking.timezone)}
            </DialogDescription>
          )}
        </DialogHeader>
        {booking && <RescheduleForm booking={booking} onDone={onClose} />}
      </DialogContent>
    </Dialog>
  )
}

function RescheduleForm({ booking, onDone }: { booking: Booking; onDone: () => void }) {
  const reschedule = useRescheduleBooking()
  const [date, setDate] = useState(() => todayIn(booking.timezone, new Date(booking.starts_at)))
  const [time, setTime] = useState('')
  const [error, setError] = useState<string | null>(null)

  const onSubmit = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!time) return setError('Elige una hora')
    try {
      await reschedule.mutateAsync({ id: booking.id, starts_at: `${date}T${time}` })
      toast.success('Reserva reprogramada')
      onDone()
    } catch (err) {
      setError(err instanceof ApiError ? (err.fields[0]?.message ?? err.message) : 'No se pudo reprogramar')
    }
  }

  return (
    <form onSubmit={onSubmit} noValidate className="grid gap-4">
      <FormAlert message={error} />
      <FormField label="Nuevo día">
        <Input
          type="date"
          value={date}
          onChange={(e) => {
            setDate(e.target.value)
            setTime('')
          }}
        />
      </FormField>
      <SlotPicker
        idPrefix="reschedule"
        serviceId={booking.service_id}
        employeeId={booking.employee_id}
        date={date}
        value={time}
        onChange={setTime}
      />
      <DialogFooter>
        <Button type="button" variant="outline" onClick={onDone}>
          Cancelar
        </Button>
        <Button type="submit" disabled={reschedule.isPending}>
          {reschedule.isPending ? 'Guardando…' : 'Reprogramar'}
        </Button>
      </DialogFooter>
    </form>
  )
}

export function CancelBookingDialog({ booking, onClose }: DialogProps) {
  const change = useChangeBookingStatus()
  const [reason, setReason] = useState('')

  const onConfirm = async () => {
    if (!booking) return
    try {
      await change.mutateAsync({ id: booking.id, status: 'cancelled', ...(reason.trim() ? { reason } : {}) })
      toast.success('Reserva cancelada')
      setReason('')
      onClose()
    } catch (err) {
      toast.error(err instanceof ApiError ? err.message : 'No se pudo cancelar')
    }
  }

  return (
    <Dialog open={booking !== null} onOpenChange={(open) => !open && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>¿Cancelar la reserva?</DialogTitle>
          {booking && (
            <DialogDescription>
              {booking.customer_name} · {booking.service_name} ·{' '}
              {formatDateTime(booking.starts_at, booking.timezone)}. El hueco quedará libre.
            </DialogDescription>
          )}
        </DialogHeader>
        <FormField label="Motivo (opcional)">
          <Textarea rows={2} maxLength={300} value={reason} onChange={(e) => setReason(e.target.value)} />
        </FormField>
        <DialogFooter>
          <Button variant="outline" onClick={onClose}>
            Volver
          </Button>
          <Button
            className="bg-destructive text-white hover:bg-destructive/90"
            onClick={onConfirm}
            disabled={change.isPending}
          >
            {change.isPending ? 'Cancelando…' : 'Cancelar reserva'}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
