import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { z } from 'zod'
import { apiRequest } from '@/shared/api/client'

export const branchSchema = z.object({
  id: z.string(),
  name: z.string(),
  address: z.string().nullable(),
  phone: z.string().nullable(),
  timezone: z.string(),
  created_at: z.string(),
  updated_at: z.string(),
})
export type Branch = z.infer<typeof branchSchema>

export const intervalSchema = z.object({
  weekday: z.number().int().min(1).max(7),
  opens_at: z.string(),
  closes_at: z.string(),
})
export type HoursInterval = z.infer<typeof intervalSchema>
const hoursSchema = z.object({ intervals: z.array(intervalSchema) })

export function useBranches() {
  return useQuery({
    queryKey: ['branches'],
    queryFn: () => apiRequest('/api/v1/branches', z.array(branchSchema)),
  })
}

/** El MVP muestra una sola sucursal: la principal (la más antigua). */
export function useMainBranch() {
  const query = useBranches()
  return { ...query, data: query.data?.[0] }
}

export type BranchUpdate = Partial<Pick<Branch, 'name' | 'timezone'>> & {
  address?: string
  phone?: string
}

export function useUpdateBranch() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({ id, ...changes }: BranchUpdate & { id: string }) =>
      apiRequest(`/api/v1/branches/${id}`, branchSchema, { method: 'PATCH', body: changes }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['branches'] }),
  })
}

export function useBusinessHours(branchId: string | undefined) {
  return useQuery({
    queryKey: ['branches', branchId, 'hours'],
    queryFn: () => apiRequest(`/api/v1/branches/${branchId}/hours`, hoursSchema),
    enabled: Boolean(branchId),
  })
}

export function useSaveBusinessHours(branchId: string | undefined) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (intervals: HoursInterval[]) =>
      apiRequest(`/api/v1/branches/${branchId}/hours`, hoursSchema, {
        method: 'PUT',
        body: { intervals },
      }),
    onSuccess: (data) => queryClient.setQueryData(['branches', branchId, 'hours'], data),
  })
}
