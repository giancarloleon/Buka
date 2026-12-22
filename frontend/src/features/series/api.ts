import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { z } from 'zod'
import { apiRequest } from '@/shared/api/client'

const seriesSchema = z.object({
  id: z.string(),
  service_id: z.string(),
  service_name: z.string(),
  employee_id: z.string(),
  employee_name: z.string(),
  customer_id: z.string(),
  customer_name: z.string(),
  first_date: z.string(),
  start_time: z.string(),
  weeks: z.number().int(),
  notes: z.string().nullable(),
  cancelled_at: z.string().nullable(),
  /** Reservas activas que quedan por delante. */
  upcoming: z.number().int(),
  next_starts_at: z.string().nullable(),
  created_at: z.string(),
})
export type Series = z.infer<typeof seriesSchema>

const seriesDateSchema = z.object({ date: z.string(), available: z.boolean(), reason: z.string().nullable() })
export type SeriesDate = z.infer<typeof seriesDateSchema>

export type SeriesPattern = {
  service_id: string
  employee_id: string
  /** AAAA-MM-DD (local). */
  first_date: string
  /** HH:MM (local). */
  start_time: string
  weeks: number
}

export type SeriesInput = SeriesPattern & {
  customer_id?: string
  customer?: { full_name: string; phone: string; email: string }
  notes?: string
}

export function useSeries() {
  return useQuery({
    queryKey: ['booking-series'],
    queryFn: () => apiRequest('/api/v1/booking-series', z.array(seriesSchema)),
  })
}

export function usePreviewSeries() {
  return useMutation({
    mutationFn: (pattern: SeriesPattern) =>
      apiRequest('/api/v1/booking-series/preview', z.object({ dates: z.array(seriesDateSchema) }), {
        method: 'POST',
        body: pattern,
      }),
  })
}

function useInvalidate() {
  const queryClient = useQueryClient()
  return () =>
    Promise.all([
      queryClient.invalidateQueries({ queryKey: ['booking-series'] }),
      queryClient.invalidateQueries({ queryKey: ['bookings'] }),
      queryClient.invalidateQueries({ queryKey: ['availability'] }),
    ])
}

export function useCreateSeries() {
  const invalidate = useInvalidate()
  return useMutation({
    mutationFn: (input: SeriesInput) =>
      apiRequest(
        '/api/v1/booking-series',
        z.object({ id: z.string(), created: z.array(z.string()), skipped: z.array(seriesDateSchema) }),
        { method: 'POST', body: input },
      ),
    onSuccess: () => invalidate(),
  })
}

export function useCancelSeries() {
  const invalidate = useInvalidate()
  return useMutation({
    mutationFn: (id: string) =>
      apiRequest(`/api/v1/booking-series/${id}/cancel`, z.object({ cancelled: z.number().int() }), {
        method: 'POST',
        body: {},
      }),
    onSuccess: () => invalidate(),
  })
}
