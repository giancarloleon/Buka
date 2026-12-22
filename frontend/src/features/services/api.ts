import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { z } from 'zod'
import { apiRequest } from '@/shared/api/client'

export const serviceSchema = z.object({
  id: z.string(),
  name: z.string(),
  description: z.string().nullable(),
  price_cents: z.number().int(),
  duration_minutes: z.number().int(),
  buffer_minutes: z.number().int(),
  is_active: z.boolean(),
  employee_ids: z.array(z.string()),
  created_at: z.string(),
  updated_at: z.string(),
})
export type Service = z.infer<typeof serviceSchema>

export type ServiceInput = {
  name: string
  description: string
  price_cents: number
  duration_minutes: number
  buffer_minutes: number
  is_active: boolean
}

export const servicesQueryKey = ['services'] as const

export function useServices() {
  return useQuery({
    queryKey: servicesQueryKey,
    queryFn: () => apiRequest('/api/v1/services', z.array(serviceSchema)),
  })
}

/** Crear o editar (según haya `id`), y después refrescar servicios y empleados. */
export function useSaveService() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({ id, ...input }: ServiceInput & { id?: string }) =>
      id
        ? apiRequest(`/api/v1/services/${id}`, serviceSchema, { method: 'PATCH', body: input })
        : apiRequest('/api/v1/services', serviceSchema, { method: 'POST', body: input }),
    onSuccess: () => invalidateCatalog(queryClient),
  })
}

export function useDeleteService() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (id: string) => apiRequest(`/api/v1/services/${id}`, z.null(), { method: 'DELETE' }),
    onSuccess: () => invalidateCatalog(queryClient),
  })
}

/** Servicios y empleados se referencian mutuamente: se refrescan juntos. */
export function invalidateCatalog(queryClient: ReturnType<typeof useQueryClient>) {
  return Promise.all([
    queryClient.invalidateQueries({ queryKey: servicesQueryKey }),
    queryClient.invalidateQueries({ queryKey: ['employees'] }),
  ])
}

// --- Tarifas por franja (F7.2) ---------------------------------------------------

export const rateSchema = z.object({
  weekday: z.number().int(),
  starts_at: z.string(),
  ends_at: z.string(),
  price_cents: z.number().int(),
})
export type Rate = z.infer<typeof rateSchema>
const ratesSchema = z.object({ rates: z.array(rateSchema) })

export function useServiceRates(serviceId: string | undefined) {
  return useQuery({
    queryKey: ['services', serviceId, 'rates'],
    queryFn: () => apiRequest(`/api/v1/services/${serviceId}/rates`, ratesSchema),
    enabled: Boolean(serviceId),
  })
}

export function useSaveServiceRates(serviceId: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (rates: Rate[]) =>
      apiRequest(`/api/v1/services/${serviceId}/rates`, ratesSchema, { method: 'PUT', body: { rates } }),
    onSuccess: (data) => {
      queryClient.setQueryData(['services', serviceId, 'rates'], data)
      // Las horas libres muestran el precio de cada franja.
      return queryClient.invalidateQueries({ queryKey: ['availability'] })
    },
  })
}
