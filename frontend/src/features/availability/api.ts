import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { z } from 'zod'
import { apiRequest } from '@/shared/api/client'

// --- Bloqueos ------------------------------------------------------------------

export const timeBlockSchema = z.object({
  id: z.string(),
  branch_id: z.string(),
  employee_id: z.string().nullable(),
  starts_at: z.string(),
  ends_at: z.string(),
  reason: z.string().nullable(),
  created_at: z.string(),
})
export type TimeBlock = z.infer<typeof timeBlockSchema>

/** Ámbito de un bloqueo: un empleado o toda la sucursal. */
export type BlockScope = { employeeId: string } | { branchId: string }

/** Próximos bloqueos. Con empleado, incluye también los de toda su sucursal. */
export function useTimeBlocks(scope: BlockScope) {
  const params = 'employeeId' in scope ? `?employee_id=${scope.employeeId}` : ''
  return useQuery({
    queryKey: ['time-blocks', scope],
    queryFn: () => apiRequest(`/api/v1/time-blocks${params}`, z.array(timeBlockSchema)),
    select: (blocks) =>
      'branchId' in scope
        ? blocks.filter((b) => b.employee_id === null && b.branch_id === scope.branchId)
        : blocks,
  })
}

/** Las horas van en hora local de la sucursal ("2027-01-04T09:00"); el servidor las convierte. */
export type NewTimeBlock = { starts_at: string; ends_at: string; reason: string }

export function useCreateTimeBlock(scope: BlockScope) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (block: NewTimeBlock) =>
      apiRequest('/api/v1/time-blocks', timeBlockSchema, {
        method: 'POST',
        body: {
          ...block,
          ...('employeeId' in scope ? { employee_id: scope.employeeId } : { branch_id: scope.branchId }),
        },
      }),
    onSuccess: () => invalidateAgenda(queryClient),
  })
}

export function useDeleteTimeBlock() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (id: string) => apiRequest(`/api/v1/time-blocks/${id}`, z.null(), { method: 'DELETE' }),
    onSuccess: () => invalidateAgenda(queryClient),
  })
}

function invalidateAgenda(queryClient: ReturnType<typeof useQueryClient>) {
  return Promise.all([
    queryClient.invalidateQueries({ queryKey: ['time-blocks'] }),
    queryClient.invalidateQueries({ queryKey: ['availability'] }),
  ])
}

// --- Disponibilidad ----------------------------------------------------------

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
export type Availability = z.infer<typeof availabilitySchema>

export function useAvailability(params: { serviceId?: string; date: string; employeeId?: string }) {
  const { serviceId, date, employeeId } = params
  return useQuery({
    queryKey: ['availability', serviceId, date, employeeId],
    queryFn: () => {
      const query = new URLSearchParams({ service_id: serviceId ?? '', date })
      if (employeeId) query.set('employee_id', employeeId)
      return apiRequest(`/api/v1/availability?${query}`, availabilitySchema)
    },
    enabled: Boolean(serviceId && date),
  })
}
