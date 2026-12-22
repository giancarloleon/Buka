import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { z } from 'zod'
import { apiRequest } from '@/shared/api/client'

export const bookingStatuses = ['pending', 'confirmed', 'cancelled', 'completed', 'no_show'] as const
export type BookingStatus = (typeof bookingStatuses)[number]

export const statusLabels: Record<BookingStatus, string> = {
  pending: 'Pendiente',
  confirmed: 'Confirmada',
  cancelled: 'Cancelada',
  completed: 'Completada',
  no_show: 'No se presentó',
}

export const bookingSchema = z.object({
  id: z.string(),
  status: z.enum(bookingStatuses),
  starts_at: z.string(),
  ends_at: z.string(),
  branch_id: z.string(),
  timezone: z.string(),
  service_id: z.string(),
  service_name: z.string(),
  employee_id: z.string(),
  employee_name: z.string(),
  customer_id: z.string(),
  customer_name: z.string(),
  customer_phone: z.string().nullable(),
  customer_email: z.string().nullable(),
  price_cents: z.number().int(),
  currency: z.string(),
  notes: z.string().nullable(),
  cancellation_reason: z.string().nullable(),
  cancelled_at: z.string().nullable(),
  /** Reserva fija a la que pertenece (F7.4). */
  series_id: z.string().nullable().default(null),
  created_at: z.string(),
  updated_at: z.string(),
})
export type Booking = z.infer<typeof bookingSchema>

type ListParams = { from: string; to: string; employeeId?: string; customerId?: string }

export function useBookings(params: ListParams, enabled = true) {
  return useQuery({
    queryKey: ['bookings', params],
    queryFn: () => {
      const q = new URLSearchParams({ from: params.from, to: params.to })
      if (params.employeeId) q.set('employee_id', params.employeeId)
      if (params.customerId) q.set('customer_id', params.customerId)
      return apiRequest(`/api/v1/bookings?${q}`, z.array(bookingSchema))
    },
    enabled,
  })
}

/** Una reserva ocupa agenda y cambia la disponibilidad y los datos del cliente. */
function useInvalidateAgenda() {
  const queryClient = useQueryClient()
  return () =>
    Promise.all([
      queryClient.invalidateQueries({ queryKey: ['bookings'] }),
      queryClient.invalidateQueries({ queryKey: ['availability'] }),
      queryClient.invalidateQueries({ queryKey: ['customers'] }),
    ])
}

export type NewCustomer = { full_name: string; phone: string; email: string }

/** `starts_at` en hora local de la sucursal ("2027-01-04T09:30"). */
export type NewBooking = {
  service_id: string
  employee_id?: string
  starts_at: string
  notes?: string
} & ({ customer_id: string } | { customer: NewCustomer })

export function useCreateBooking() {
  const invalidate = useInvalidateAgenda()
  return useMutation({
    mutationFn: (booking: NewBooking) =>
      apiRequest('/api/v1/bookings', bookingSchema, { method: 'POST', body: booking }),
    onSuccess: () => invalidate(),
  })
}

export function useRescheduleBooking() {
  const invalidate = useInvalidateAgenda()
  return useMutation({
    mutationFn: ({ id, ...body }: { id: string; starts_at: string; employee_id?: string }) =>
      apiRequest(`/api/v1/bookings/${id}/reschedule`, bookingSchema, { method: 'POST', body }),
    onSuccess: () => invalidate(),
  })
}

export function useChangeBookingStatus() {
  const invalidate = useInvalidateAgenda()
  return useMutation({
    mutationFn: ({ id, ...body }: { id: string; status: BookingStatus; reason?: string }) =>
      apiRequest(`/api/v1/bookings/${id}/status`, bookingSchema, { method: 'POST', body }),
    onSuccess: () => invalidate(),
  })
}

/**
 * Acciones disponibles según el estado (refleja `bookings/domain.rs`; el
 * backend es quien decide). Completar o "no se presentó" solo tras empezar.
 */
export function availableActions(b: Pick<Booking, 'status' | 'starts_at'>, now: Date = new Date()) {
  const started = new Date(b.starts_at) <= now
  const active = b.status === 'pending' || b.status === 'confirmed'
  return {
    confirm: b.status === 'pending',
    complete: b.status === 'confirmed' && started,
    noShow: b.status === 'confirmed' && started,
    reschedule: active,
    cancel: active,
  }
}
