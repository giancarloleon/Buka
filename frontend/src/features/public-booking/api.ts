import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { z } from 'zod'
import { apiRequest } from '@/shared/api/client'

const profileSchema = z.object({
  business: z.object({
    name: z.string(),
    slug: z.string(),
    business_type: z.enum(['barbershop', 'hair_salon', 'sports_court']),
    timezone: z.string(),
    currency: z.string(),
    max_advance_days: z.number().int(),
    address: z.string().nullable(),
    phone: z.string().nullable(),
    /** Horas que el cliente puede elegir en una misma reserva (F7.3). */
    max_public_slots: z.number().int().default(1),
  }),
  services: z.array(
    z.object({
      id: z.string(),
      name: z.string(),
      description: z.string().nullable(),
      price_cents: z.number().int(),
      /** Rango con las tarifas por franja (sin franjas, igual a `price_cents`). */
      min_price_cents: z.number().int().optional(),
      max_price_cents: z.number().int().optional(),
      duration_minutes: z.number().int(),
      employee_ids: z.array(z.string()),
    }),
  ),
  employees: z.array(z.object({ id: z.string(), display_name: z.string() })),
  opening_hours: z
    .array(z.object({ weekday: z.number().int(), opens_at: z.string(), closes_at: z.string() }))
    .default([]),
})
export type PublicProfile = z.infer<typeof profileSchema>
export type PublicService = PublicProfile['services'][number]

const availabilitySchema = z.object({
  date: z.string(),
  timezone: z.string(),
  slots: z.array(
    z.object({
      starts_at: z.string(),
      ends_at: z.string(),
      employee_ids: z.array(z.string()),
      /** Precio de empezar a esa hora (tarifa de la franja o precio base). */
      price_cents: z.number().int().optional(),
    }),
  ),
})

export const publicBookingSchema = z.object({
  id: z.string(),
  status: z.enum(['pending', 'confirmed', 'cancelled', 'completed', 'no_show']),
  service_id: z.string(),
  employee_id: z.string(),
  starts_at: z.string(),
  ends_at: z.string(),
  timezone: z.string(),
  business_name: z.string(),
  service_name: z.string(),
  employee_name: z.string(),
  customer_name: z.string(),
  price_cents: z.number().int(),
  currency: z.string(),
  /** Lo que el cliente puede hacer ahora, según las reglas del negocio. */
  can_cancel: z.boolean(),
  can_reschedule: z.boolean(),
  /** Último momento para cancelar o cambiar online. */
  changes_until: z.string().nullable(),
  reschedules_left: z.number().int(),
})
export type PublicBooking = z.infer<typeof publicBookingSchema>

const linkSchema = publicBookingSchema.extend({ manage_token: z.string() })
/** La primera hora y, en `also`, las demás reservadas a la vez (cada una con su enlace). */
const createdSchema = linkSchema.extend({ also: z.array(linkSchema).default([]) })
export type PublicBookingCreated = z.infer<typeof createdSchema>

const base = (slug: string) => `/api/v1/public/${encodeURIComponent(slug)}`

export function usePublicProfile(slug: string) {
  return useQuery({
    queryKey: ['public', slug],
    queryFn: () => apiRequest(base(slug), profileSchema),
    retry: false,
  })
}

export function usePublicAvailability(
  slug: string,
  params: { serviceId?: string; date: string; employeeId?: string },
) {
  return useQuery({
    queryKey: ['public', slug, 'availability', params],
    queryFn: () => {
      const q = new URLSearchParams({ service_id: params.serviceId ?? '', date: params.date })
      if (params.employeeId) q.set('employee_id', params.employeeId)
      return apiRequest(`${base(slug)}/availability?${q}`, availabilitySchema)
    },
    enabled: Boolean(params.serviceId && params.date),
  })
}

const availableDaysSchema = z.object({ available: z.array(z.string()) })

/** Días (de `from`, durante `days`) con alguna hora libre. */
export function usePublicAvailableDays(
  slug: string,
  params: { serviceId?: string; from: string; days: number; employeeId?: string },
) {
  return useQuery({
    queryKey: ['public', slug, 'availability', 'days', params],
    queryFn: () => {
      const q = new URLSearchParams({
        service_id: params.serviceId ?? '',
        from: params.from,
        days: String(params.days),
      })
      if (params.employeeId) q.set('employee_id', params.employeeId)
      return apiRequest(`${base(slug)}/availability/days?${q}`, availableDaysSchema)
    },
    enabled: Boolean(params.serviceId && params.from),
    retry: false,
  })
}

export type PublicBookingInput = {
  service_id: string
  employee_id?: string
  /** Hora local del negocio, "2027-01-04T09:30". */
  starts_at: string
  /** Horas adicionales del mismo servicio (hasta `max_public_slots` en total). */
  extra_starts_at?: string[]
  customer: { full_name: string; phone: string; email: string }
  notes?: string
}

export function useCreatePublicBooking(slug: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (input: PublicBookingInput) =>
      apiRequest(`${base(slug)}/bookings`, createdSchema, { method: 'POST', body: input }),
    // Si la hora se acaba de ocupar, las horas mostradas deben refrescarse.
    onSettled: () => queryClient.invalidateQueries({ queryKey: ['public', slug, 'availability'] }),
  })
}

export function usePublicBooking(slug: string, id: string, token: string) {
  return useQuery({
    queryKey: ['public', slug, 'booking', id, token],
    queryFn: () =>
      apiRequest(`${base(slug)}/bookings/${id}?token=${encodeURIComponent(token)}`, publicBookingSchema),
    enabled: Boolean(token),
    retry: false,
  })
}

export function useCancelPublicBooking(slug: string, id: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (token: string) =>
      apiRequest(`${base(slug)}/bookings/${id}/cancel`, publicBookingSchema, {
        method: 'POST',
        body: { token },
      }),
    onSuccess: (booking) =>
      queryClient.setQueriesData({ queryKey: ['public', slug, 'booking', id] }, booking),
  })
}

export type PublicRescheduleInput = {
  token: string
  /** Hora local del negocio, "2027-01-04T09:30". */
  starts_at: string
  /** Sin profesional: el primero libre. */
  employee_id?: string
}

export function useReschedulePublicBooking(slug: string, id: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (input: PublicRescheduleInput) =>
      apiRequest(`${base(slug)}/bookings/${id}/reschedule`, publicBookingSchema, {
        method: 'POST',
        body: input,
      }),
    onSuccess: (booking) =>
      queryClient.setQueriesData({ queryKey: ['public', slug, 'booking', id] }, booking),
    // La hora anterior queda libre y la nueva ocupada (o se acaba de ocupar).
    onSettled: () => queryClient.invalidateQueries({ queryKey: ['public', slug, 'availability'] }),
  })
}

/** Enlace (relativo) para gestionar la reserva. */
export function manageLink(slug: string, id: string, token: string): string {
  return `/b/${slug}/reserva/${id}?token=${encodeURIComponent(token)}`
}
