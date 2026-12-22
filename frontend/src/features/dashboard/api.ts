import { useQuery } from '@tanstack/react-query'
import { z } from 'zod'
import { apiRequest } from '@/shared/api/client'

const breakdownSchema = z.object({
  id: z.string(),
  name: z.string(),
  bookings: z.number().int(),
  revenue_cents: z.number().int(),
})

export const summarySchema = z.object({
  timezone: z.string(),
  currency: z.string(),
  from_date: z.string(),
  to_date: z.string(),
  totals: z.object({
    bookings: z.number().int(),
    pending: z.number().int(),
    confirmed: z.number().int(),
    completed: z.number().int(),
    cancelled: z.number().int(),
    no_show: z.number().int(),
    revenue_completed_cents: z.number().int(),
    revenue_expected_cents: z.number().int(),
    new_customers: z.number().int(),
  }),
  by_day: z.array(
    z.object({ date: z.string(), bookings: z.number().int(), revenue_cents: z.number().int() }),
  ),
  by_service: z.array(breakdownSchema),
  by_employee: z.array(breakdownSchema),
})
export type Summary = z.infer<typeof summarySchema>
export type DayStat = Summary['by_day'][number]
export type Breakdown = Summary['by_service'][number]

export function useDashboardSummary(range: { from: string; to: string }, enabled: boolean) {
  return useQuery({
    queryKey: ['dashboard', 'summary', range],
    queryFn: () =>
      apiRequest(`/api/v1/dashboard/summary?from_date=${range.from}&to_date=${range.to}`, summarySchema),
    enabled,
  })
}

const minutes = { open_minutes: z.number().int(), booked_minutes: z.number().int() }

export const occupancySchema = z.object({
  timezone: z.string(),
  from_date: z.string(),
  to_date: z.string(),
  totals: z.object(minutes),
  by_resource: z.array(z.object({ id: z.string(), name: z.string(), ...minutes })),
  heatmap: z.array(z.object({ weekday: z.number().int(), hour: z.number().int(), ...minutes })),
})
export type Occupancy = z.infer<typeof occupancySchema>
export type HeatCell = Occupancy['heatmap'][number]

/** Ocupación del periodo (plan Pro). */
export function useOccupancy(range: { from: string; to: string }, enabled: boolean) {
  return useQuery({
    queryKey: ['analytics', 'occupancy', range],
    queryFn: () =>
      apiRequest(`/api/v1/analytics/occupancy?from_date=${range.from}&to_date=${range.to}`, occupancySchema),
    enabled,
  })
}

/** «75 %» o «—» si no hubo horario abierto. */
export function occupancyPercent(booked: number, open: number): string {
  return open === 0 ? '—' : `${Math.round((booked / open) * 100)} %`
}

const channelSchema = z.enum(['online', 'panel', 'recurring'])
export type Channel = z.infer<typeof channelSchema>

export const customersReportSchema = z.object({
  timezone: z.string(),
  currency: z.string(),
  from_date: z.string(),
  to_date: z.string(),
  customers: z.object({ active: z.number().int(), returning: z.number().int(), new: z.number().int() }),
  top_customers: z.array(
    z.object({
      id: z.string(),
      name: z.string(),
      bookings: z.number().int(),
      no_shows: z.number().int(),
      revenue_cents: z.number().int(),
    }),
  ),
  channels: z.array(
    z.object({
      channel: channelSchema,
      bookings: z.number().int(),
      cancelled: z.number().int(),
      completed: z.number().int(),
      no_show: z.number().int(),
      revenue_cents: z.number().int(),
    }),
  ),
})
export type CustomersReport = z.infer<typeof customersReportSchema>

/** Clientes nuevos y recurrentes, mejores clientes y canal de las reservas (plan Pro). */
export function useCustomersReport(range: { from: string; to: string }, enabled: boolean) {
  return useQuery({
    queryKey: ['analytics', 'customers', range],
    queryFn: () =>
      apiRequest(
        `/api/v1/analytics/customers?from_date=${range.from}&to_date=${range.to}`,
        customersReportSchema,
      ),
    enabled,
  })
}
