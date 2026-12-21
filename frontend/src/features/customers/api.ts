import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { z } from 'zod'
import { apiRequest } from '@/shared/api/client'

export const customerSchema = z.object({
  id: z.string(),
  full_name: z.string(),
  email: z.string().nullable(),
  phone: z.string().nullable(),
  notes: z.string().nullable(),
  bookings_count: z.number().int(),
  last_booking_at: z.string().nullable(),
  created_at: z.string(),
  updated_at: z.string(),
})
export type Customer = z.infer<typeof customerSchema>

export type CustomerInput = { full_name: string; email: string; phone: string; notes: string }

export function useCustomers(search: string) {
  const q = search.trim()
  return useQuery({
    queryKey: ['customers', 'list', q],
    queryFn: () =>
      apiRequest(`/api/v1/customers${q ? `?q=${encodeURIComponent(q)}` : ''}`, z.array(customerSchema)),
    placeholderData: (previous) => previous,
  })
}

export function useCustomer(id: string | undefined) {
  return useQuery({
    queryKey: ['customers', 'detail', id],
    queryFn: () => apiRequest(`/api/v1/customers/${id}`, customerSchema),
    enabled: Boolean(id),
  })
}

export function useSaveCustomer() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({ id, ...input }: CustomerInput & { id?: string }) =>
      id
        ? apiRequest(`/api/v1/customers/${id}`, customerSchema, { method: 'PATCH', body: input })
        : apiRequest('/api/v1/customers', customerSchema, { method: 'POST', body: input }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['customers'] }),
  })
}
