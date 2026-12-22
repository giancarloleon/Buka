import { useQuery } from '@tanstack/react-query'
import { z } from 'zod'
import { apiDownload, apiRequest } from '@/shared/api/client'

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

const periodStatsSchema = z.object({
  from_date: z.string(),
  to_date: z.string(),
  totals: summarySchema.shape.totals,
  occupancy: z.object(minutes),
})

export const comparisonSchema = z.object({
  currency: z.string(),
  current: periodStatsSchema,
  previous: periodStatsSchema,
})
export type Comparison = z.infer<typeof comparisonSchema>

type Range = { from: string; to: string }

/** Totales y ocupación del periodo y del de referencia (plan Pro). */
export function useComparison(range: Range, previous: Range, enabled: boolean) {
  return useQuery({
    queryKey: ['analytics', 'comparison', range, previous],
    queryFn: () =>
      apiRequest(
        `/api/v1/analytics/comparison?from_date=${range.from}&to_date=${range.to}` +
          `&previous_from=${previous.from}&previous_to=${previous.to}`,
        comparisonSchema,
      ),
    enabled,
  })
}

/** Descarga las reservas del periodo en CSV (plan Pro). */
export function downloadBookingsCsv(range: Range): Promise<void> {
  return apiDownload(
    `/api/v1/analytics/bookings.csv?from_date=${range.from}&to_date=${range.to}`,
    `reservas-${range.from}-${range.to}.csv`,
  )
}

/** Cambio relativo en % (redondeado), o `null` si no hay base con la que comparar. */
export function relativeChange(current: number, previous: number): number | null {
  return previous === 0 ? null : Math.round(((current - previous) / previous) * 100)
}

/** Diferencia en puntos entre dos proporciones `[parte, total]`, o `null` sin datos en alguna. */
export function pointsChange(current: [number, number], previous: [number, number]): number | null {
  const [cp, ct] = current
  const [pp, pt] = previous
  if (ct === 0 || pt === 0) return null
  return Math.round((cp / ct) * 100) - Math.round((pp / pt) * 100)
}

/** «+12 % que la semana pasada», «Igual que el mes pasado», o `undefined` si no hay con qué comparar. */
export function changeText(change: number | null, unit: '%' | 'pts', label: string): string | undefined {
  if (change === null) return undefined
  if (change === 0) return `Igual que ${label}`
  return `${change > 0 ? '+' : '−'}${Math.abs(change)} ${unit} que ${label}`
}
