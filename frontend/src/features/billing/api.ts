import { useQuery } from '@tanstack/react-query'
import { z } from 'zod'
import { ApiError, apiRequest } from '@/shared/api/client'

const limitsSchema = z.object({
  max_active_employees: z.number().nullable(),
  max_monthly_bookings: z.number().nullable(),
  team_accounts: z.boolean(),
  reminders: z.boolean(),
  analytics: z.boolean(),
})
export type Limits = z.infer<typeof limitsSchema>

const billingSchema = z.object({
  plan: z.enum(['free', 'pro']),
  status: z.enum(['trialing', 'active', 'expired', 'free']),
  pro_until: z.string().nullable(),
  trial_days_left: z.number().nullable(),
  limits: limitsSchema,
  free_limits: limitsSchema,
  pro_limits: limitsSchema,
  usage: z.object({ active_employees: z.number(), bookings_this_month: z.number() }),
  pro_price: z.object({ amount_cents: z.number(), currency: z.string() }),
  payment_instructions: z.string().nullable(),
})
export type Billing = z.infer<typeof billingSchema>

export const billingQueryKey = ['billing'] as const

/** Plan de la empresa activa. Solo propietario y administradores (`enabled`). */
export function useBilling(enabled = true) {
  return useQuery({
    queryKey: billingQueryKey,
    queryFn: () => apiRequest('/api/v1/billing', billingSchema),
    enabled,
  })
}

/** Días de prueba a partir de los que se avisa en todo el panel. */
export const TRIAL_WARNING_DAYS = 3

/** `true` si la API rechazó la acción por un límite del plan (402 `plan_limit`). */
export function isPlanLimitError(error: unknown): boolean {
  return error instanceof ApiError && error.code === 'plan_limit'
}
