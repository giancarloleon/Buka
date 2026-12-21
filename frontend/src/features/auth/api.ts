import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { z } from 'zod'
import { ApiError, apiRequest } from '@/shared/api/client'
import type { ForgotPasswordValues, LoginValues, RegisterValues } from './schemas'

export const roleSchema = z.enum(['owner', 'admin', 'employee'])
export type Role = z.infer<typeof roleSchema>

export const meSchema = z.object({
  user: z.object({
    id: z.string(),
    email: z.string(),
    full_name: z.string(),
    is_superadmin: z.boolean(),
  }),
  tenant: z.object({ id: z.string(), slug: z.string(), name: z.string(), role: roleSchema }).nullable(),
})
export type Me = z.infer<typeof meSchema>

export const meQueryKey = ['auth', 'me'] as const

/** Sesión actual. `null` = sin sesión (un 401 no es un error para la UI). */
export function useMe() {
  return useQuery({
    queryKey: meQueryKey,
    queryFn: async (): Promise<Me | null> => {
      try {
        return await apiRequest('/api/v1/auth/me', meSchema)
      } catch (error) {
        if (error instanceof ApiError && error.status === 401) return null
        throw error
      }
    },
    staleTime: 5 * 60_000,
    retry: false,
  })
}

export function useLogin() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (values: LoginValues) =>
      apiRequest('/api/v1/auth/login', meSchema, { method: 'POST', body: values }),
    onSuccess: (me) => {
      queryClient.clear()
      queryClient.setQueryData(meQueryKey, me)
    },
  })
}

export function useRegister() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (values: RegisterValues) =>
      apiRequest('/api/v1/auth/register', meSchema, { method: 'POST', body: values }),
    onSuccess: (me) => {
      queryClient.clear()
      queryClient.setQueryData(meQueryKey, me)
    },
  })
}

export function useLogout() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: () => apiRequest('/api/v1/auth/logout', z.null(), { method: 'POST' }),
    // Se borra todo el estado en caché: ningún dato del usuario queda en memoria.
    onSettled: () => {
      queryClient.clear()
      queryClient.setQueryData(meQueryKey, null)
    },
  })
}

const messageSchema = z.object({ message: z.string() })

export function useForgotPassword() {
  return useMutation({
    mutationFn: (values: ForgotPasswordValues) =>
      apiRequest('/api/v1/auth/password/forgot', messageSchema, { method: 'POST', body: values }),
  })
}

export function useResetPassword() {
  return useMutation({
    mutationFn: (values: { token: string; new_password: string }) =>
      apiRequest('/api/v1/auth/password/reset', z.null(), { method: 'POST', body: values }),
  })
}

/**
 * ¿Puede el usuario gestionar el catálogo y la configuración? Refleja la matriz
 * de permisos del backend (`authz.rs`); es solo para no ofrecer acciones que fallarían.
 */
export function useCanManage(): boolean {
  const { data: me } = useMe()
  return me?.tenant?.role === 'owner' || me?.tenant?.role === 'admin'
}
