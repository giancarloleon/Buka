import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { z } from 'zod'
import { apiRequest } from '@/shared/api/client'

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
