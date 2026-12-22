import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { z } from 'zod'
import { ApiError, apiRequest } from '@/shared/api/client'
import { type Vocabulary, vocabularyFor } from '@/shared/lib/vocabulary'
import type { ForgotPasswordValues, LoginValues, RegisterValues } from './schemas'

export const roleSchema = z.enum(['owner', 'admin', 'employee'])
export type Role = z.infer<typeof roleSchema>

export const meSchema = z.object({
  user: z.object({
    id: z.string(),
    email: z.string(),
    full_name: z.string(),
    is_superadmin: z.boolean(),
    /** Hasta que se verifica, la página pública no se publica ni se puede invitar al equipo. */
    email_verified: z.boolean(),
    /** Pide un código de la app de autenticación al iniciar sesión. */
    two_factor_enabled: z.boolean(),
    /** Email nuevo a la espera de que se abra el enlace enviado a esa dirección. */
    pending_email: z.string().nullable(),
  }),
  tenant: z
    .object({
      id: z.string(),
      slug: z.string(),
      name: z.string(),
      role: roleSchema,
      /** Ficha de empleado vinculada a la cuenta en esta empresa. */
      employee_id: z.string().nullable(),
      /** Decide el vocabulario del panel (empleados o canchas). */
      business_type: z.enum(['barbershop', 'hair_salon', 'sports_court']).default('barbershop'),
    })
    .nullable(),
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

/** Contraseña correcta en una cuenta con 2FA: falta el código (la cookie `rp_2fa` lo identifica). */
const twoFactorRequiredSchema = z.object({ two_factor_required: z.literal(true) })
const loginResponseSchema = z.union([meSchema, twoFactorRequiredSchema])
export type LoginResult = { kind: 'session'; me: Me } | { kind: 'two_factor' }

export function useLogin() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: async (values: LoginValues): Promise<LoginResult> => {
      const res = await apiRequest('/api/v1/auth/login', loginResponseSchema, {
        method: 'POST',
        body: values,
      })
      return 'user' in res ? { kind: 'session', me: res } : { kind: 'two_factor' }
    },
    onSuccess: (result) => {
      if (result.kind !== 'session') return
      queryClient.clear()
      queryClient.setQueryData(meQueryKey, result.me)
    },
  })
}

/** Segundo paso del login: código de la app o código de recuperación. */
export function useLoginTwoFactor() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (code: string) =>
      apiRequest('/api/v1/auth/login/2fa', meSchema, { method: 'POST', body: { code } }),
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

/** Abre el enlace del correo de verificación (con o sin sesión). */
export function useVerifyEmail() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (token: string) =>
      apiRequest('/api/v1/auth/email/verify', z.null(), { method: 'POST', body: { token } }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: meQueryKey }),
  })
}

export function useResendVerification() {
  return useMutation({
    mutationFn: () => apiRequest('/api/v1/auth/email/resend', messageSchema, { method: 'POST' }),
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
/** Textos del panel según el tipo de la empresa activa. */
export function useVocabulary(): Vocabulary {
  const { data: me } = useMe()
  return vocabularyFor(me?.tenant?.business_type)
}

export function useCanManage(): boolean {
  const { data: me } = useMe()
  return me?.tenant?.role === 'owner' || me?.tenant?.role === 'admin'
}

const membershipSchema = z.object({ id: z.string(), slug: z.string(), name: z.string(), role: roleSchema })

/** Empresas a las que pertenece el usuario (para cambiar de empresa activa). */
export function useTenants(enabled: boolean) {
  return useQuery({
    queryKey: ['auth', 'tenants'],
    queryFn: () => apiRequest('/api/v1/auth/tenants', z.array(membershipSchema)),
    enabled,
  })
}

export function useSwitchTenant() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (tenantId: string) =>
      apiRequest('/api/v1/auth/switch-tenant', meSchema, { method: 'POST', body: { tenant_id: tenantId } }),
    // Todo lo cargado pertenece a la empresa anterior: se descarta.
    onSuccess: (me) => {
      queryClient.clear()
      queryClient.setQueryData(meQueryKey, me)
    },
  })
}

/** ¿Es la ficha de empleado de la propia cuenta? (un empleado gestiona su propia agenda) */
export function useIsOwnEmployee(employeeId: string | undefined): boolean {
  const { data: me } = useMe()
  return Boolean(employeeId) && me?.tenant?.employee_id === employeeId
}

/**
 * ¿Es un empleado cuya cuenta no está vinculada a una ficha? Entonces no gestiona reservas.
 * En canchas nunca: allí el rol empleado es recepción y gestiona todas.
 */
export function useIsUnlinkedEmployee(): boolean {
  const { data: me } = useMe()
  const tenant = me?.tenant
  return tenant?.role === 'employee' && !tenant.employee_id && tenant.business_type !== 'sports_court'
}
