import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { z } from 'zod'
import { apiRequest } from '@/shared/api/client'
import { meQueryKey } from '@/features/auth/api'

export const tenantSchema = z.object({
  id: z.string(),
  slug: z.string(),
  name: z.string(),
  business_type: z.enum(['barbershop', 'hair_salon', 'sports_court']),
  timezone: z.string(),
  currency: z.string(),
  slot_interval_minutes: z.number().int(),
  min_advance_minutes: z.number().int(),
  max_advance_days: z.number().int(),
  require_booking_approval: z.boolean(),
  reminders_enabled: z.boolean(),
  reminder_hours_before: z.number().int(),
  notify_team: z.boolean(),
  customer_change_min_hours: z.number().int(),
  customer_max_reschedules: z.number().int(),
  /** Horas que el cliente puede elegir en una reserva online (1 a 4). */
  max_public_slots: z.number().int().default(1),
  created_at: z.string(),
  updated_at: z.string(),
})
export type Tenant = z.infer<typeof tenantSchema>

const tenantQueryKey = ['tenant', 'current'] as const

export function useTenant() {
  return useQuery({
    queryKey: tenantQueryKey,
    queryFn: () => apiRequest('/api/v1/tenant', tenantSchema),
  })
}

export type TenantUpdate = Partial<
  Pick<
    Tenant,
    | 'name'
    | 'timezone'
    | 'currency'
    | 'slot_interval_minutes'
    | 'min_advance_minutes'
    | 'max_advance_days'
    | 'require_booking_approval'
    | 'reminders_enabled'
    | 'reminder_hours_before'
    | 'notify_team'
    | 'customer_change_min_hours'
    | 'customer_max_reschedules'
    | 'max_public_slots'
  >
>

export function useUpdateTenant() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (changes: TenantUpdate) =>
      apiRequest('/api/v1/tenant', tenantSchema, { method: 'PATCH', body: changes }),
    onSuccess: (tenant) => {
      queryClient.setQueryData(tenantQueryKey, tenant)
      // El nombre aparece en la cabecera, que lee de /me.
      void queryClient.invalidateQueries({ queryKey: meQueryKey })
    },
  })
}
