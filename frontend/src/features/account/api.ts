import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { z } from 'zod'
import { apiRequest } from '@/shared/api/client'
import { meQueryKey } from '@/features/auth/api'

export const sessionSchema = z.object({
  id: z.string(),
  /** Resumen del navegador y sistema, p. ej. "Chrome en Windows". */
  device: z.string(),
  created_at: z.string(),
  last_seen_at: z.string(),
  /** Es la sesión de este navegador. */
  current: z.boolean(),
})
export type Session = z.infer<typeof sessionSchema>

const sessionsQueryKey = ['auth', 'sessions'] as const

export function useSessions() {
  return useQuery({
    queryKey: sessionsQueryKey,
    queryFn: () => apiRequest('/api/v1/auth/sessions', z.array(sessionSchema)),
  })
}

export function useRevokeSession() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (id: string) => apiRequest(`/api/v1/auth/sessions/${id}`, z.null(), { method: 'DELETE' }),
    onSettled: () => queryClient.invalidateQueries({ queryKey: sessionsQueryKey }),
  })
}

export function useRevokeOtherSessions() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: () => apiRequest('/api/v1/auth/sessions/revoke-others', z.null(), { method: 'POST' }),
    onSettled: () => queryClient.invalidateQueries({ queryKey: sessionsQueryKey }),
  })
}

export function useChangePassword() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (values: { current_password: string; new_password: string }) =>
      apiRequest('/api/v1/auth/password/change', z.null(), { method: 'POST', body: values }),
    // Las demás sesiones se cierran en el servidor.
    onSuccess: () => queryClient.invalidateQueries({ queryKey: sessionsQueryKey }),
  })
}

// --- Verificación en dos pasos ----------------------------------------------------

const twoFactorStatusSchema = z.object({ enabled: z.boolean(), recovery_codes_remaining: z.number() })
const twoFactorSetupSchema = z.object({ secret: z.string(), otpauth_uri: z.string() })
export type TwoFactorSetup = z.infer<typeof twoFactorSetupSchema>
const recoveryCodesSchema = z.object({ recovery_codes: z.array(z.string()) })

const twoFactorQueryKey = ['auth', '2fa'] as const

export function useTwoFactorStatus() {
  return useQuery({
    queryKey: twoFactorQueryKey,
    queryFn: () => apiRequest('/api/v1/auth/2fa', twoFactorStatusSchema),
  })
}

/** Tras activar o desactivar cambian el estado, el perfil y las sesiones (se cierran las demás). */
function useInvalidateSecurity() {
  const queryClient = useQueryClient()
  return () =>
    Promise.all([
      queryClient.invalidateQueries({ queryKey: twoFactorQueryKey }),
      queryClient.invalidateQueries({ queryKey: meQueryKey }),
      queryClient.invalidateQueries({ queryKey: sessionsQueryKey }),
    ])
}

/** Primer paso: genera el secreto para la app (pide la contraseña). */
export function useStartTwoFactor() {
  return useMutation({
    mutationFn: (password: string) =>
      apiRequest('/api/v1/auth/2fa/setup', twoFactorSetupSchema, { method: 'POST', body: { password } }),
  })
}

/** Segundo paso: confirma el primer código y devuelve los códigos de recuperación. */
export function useEnableTwoFactor() {
  const invalidate = useInvalidateSecurity()
  return useMutation({
    mutationFn: (code: string) =>
      apiRequest('/api/v1/auth/2fa/enable', recoveryCodesSchema, { method: 'POST', body: { code } }),
    onSuccess: invalidate,
  })
}

export function useDisableTwoFactor() {
  const invalidate = useInvalidateSecurity()
  return useMutation({
    mutationFn: (values: { password: string; code: string }) =>
      apiRequest('/api/v1/auth/2fa/disable', z.null(), { method: 'POST', body: values }),
    onSuccess: invalidate,
  })
}

export function useRegenerateRecoveryCodes() {
  const invalidate = useInvalidateSecurity()
  return useMutation({
    mutationFn: (values: { password: string; code: string }) =>
      apiRequest('/api/v1/auth/2fa/recovery-codes', recoveryCodesSchema, { method: 'POST', body: values }),
    onSuccess: invalidate,
  })
}

// --- Cambio de email -----------------------------------------------------------------

const messageSchema = z.object({ message: z.string() })

export function useRequestEmailChange() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (values: { new_email: string; password: string }) =>
      apiRequest('/api/v1/auth/email/change', messageSchema, { method: 'POST', body: values }),
    // El perfil muestra el email pendiente.
    onSuccess: () => queryClient.invalidateQueries({ queryKey: meQueryKey }),
  })
}

/** Abre el enlace enviado al email nuevo (con o sin sesión). */
export function useConfirmEmailChange() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (token: string) =>
      apiRequest('/api/v1/auth/email/change/confirm', z.null(), { method: 'POST', body: { token } }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: meQueryKey }),
  })
}
