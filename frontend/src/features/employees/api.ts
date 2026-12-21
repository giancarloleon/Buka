import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { z } from 'zod'
import { type HoursInterval, intervalSchema } from '@/features/branches/api'
import { invalidateCatalog } from '@/features/services/api'
import { apiRequest } from '@/shared/api/client'

export const employeeSchema = z.object({
  id: z.string(),
  branch_id: z.string(),
  /** Cuenta de usuario vinculada (si entra al panel). */
  user_id: z.string().nullable(),
  display_name: z.string(),
  email: z.string().nullable(),
  phone: z.string().nullable(),
  is_active: z.boolean(),
  service_ids: z.array(z.string()),
  created_at: z.string(),
  updated_at: z.string(),
})
export type Employee = z.infer<typeof employeeSchema>

export type EmployeeInput = {
  display_name: string
  email: string
  phone: string
  is_active: boolean
  service_ids: string[]
}

export function useEmployees() {
  return useQuery({
    queryKey: ['employees'],
    queryFn: () => apiRequest('/api/v1/employees', z.array(employeeSchema)),
  })
}

/**
 * Crear (con sucursal y servicios en una sola petición) o editar. Al editar,
 * los datos y los servicios van en dos peticiones: PATCH y PUT /services.
 */
export function useSaveEmployee() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: async ({
      id,
      branch_id,
      service_ids,
      ...data
    }: EmployeeInput & { id?: string; branch_id: string }) => {
      if (!id) {
        return apiRequest('/api/v1/employees', employeeSchema, {
          method: 'POST',
          body: { ...data, branch_id, service_ids },
        })
      }
      await apiRequest(`/api/v1/employees/${id}`, employeeSchema, { method: 'PATCH', body: data })
      return apiRequest(`/api/v1/employees/${id}/services`, employeeSchema, {
        method: 'PUT',
        body: { service_ids },
      })
    },
    onSuccess: () => invalidateCatalog(queryClient),
  })
}

export function useDeleteEmployee() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (id: string) => apiRequest(`/api/v1/employees/${id}`, z.null(), { method: 'DELETE' }),
    onSuccess: () => invalidateCatalog(queryClient),
  })
}

export function useEmployee(id: string | undefined) {
  return useQuery({
    queryKey: ['employees', id],
    queryFn: () => apiRequest(`/api/v1/employees/${id}`, employeeSchema),
    enabled: Boolean(id),
  })
}

const scheduleSchema = z.object({ intervals: z.array(intervalSchema), uses_business_hours: z.boolean() })

export function useEmployeeSchedule(id: string) {
  return useQuery({
    queryKey: ['employees', id, 'schedule'],
    queryFn: () => apiRequest(`/api/v1/employees/${id}/schedule`, scheduleSchema),
  })
}

/** Guarda el horario propio del empleado. Una lista vacía vuelve al horario del local. */
export function useSaveEmployeeSchedule(id: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (intervals: HoursInterval[]) =>
      apiRequest(`/api/v1/employees/${id}/schedule`, scheduleSchema, { method: 'PUT', body: { intervals } }),
    onSuccess: (data) => {
      queryClient.setQueryData(['employees', id, 'schedule'], data)
      void queryClient.invalidateQueries({ queryKey: ['availability'] })
    },
  })
}
