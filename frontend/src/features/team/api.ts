import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { z } from 'zod'
import { meQueryKey, meSchema, roleSchema } from '@/features/auth/api'
import { apiRequest } from '@/shared/api/client'

const memberSchema = z.object({
  user_id: z.string(),
  full_name: z.string(),
  email: z.string(),
  role: roleSchema,
  employee_id: z.string().nullable(),
  employee_name: z.string().nullable(),
  joined_at: z.string(),
})
export type Member = z.infer<typeof memberSchema>

const invitationSchema = z.object({
  id: z.string(),
  email: z.string(),
  role: roleSchema,
  employee_id: z.string().nullable(),
  employee_name: z.string().nullable(),
  expires_at: z.string(),
  created_at: z.string(),
})
export type Invitation = z.infer<typeof invitationSchema>

export function useMembers() {
  return useQuery({
    queryKey: ['team', 'members'],
    queryFn: () => apiRequest('/api/v1/team/members', z.array(memberSchema)),
  })
}

export function useInvitations() {
  return useQuery({
    queryKey: ['team', 'invitations'],
    queryFn: () => apiRequest('/api/v1/team/invitations', z.array(invitationSchema)),
  })
}

function useInvalidateTeam() {
  const queryClient = useQueryClient()
  return () =>
    Promise.all([
      queryClient.invalidateQueries({ queryKey: ['team'] }),
      queryClient.invalidateQueries({ queryKey: ['employees'] }),
    ])
}

export function useInvite() {
  const invalidate = useInvalidateTeam()
  return useMutation({
    mutationFn: (body: { email: string; role: 'admin' | 'employee'; employee_id?: string }) =>
      apiRequest('/api/v1/team/invitations', invitationSchema, { method: 'POST', body }),
    onSuccess: () => invalidate(),
  })
}

export function useRevokeInvitation() {
  const invalidate = useInvalidateTeam()
  return useMutation({
    mutationFn: (id: string) => apiRequest(`/api/v1/team/invitations/${id}`, z.null(), { method: 'DELETE' }),
    onSuccess: () => invalidate(),
  })
}

export function useRemoveMember() {
  const invalidate = useInvalidateTeam()
  return useMutation({
    mutationFn: (userId: string) =>
      apiRequest(`/api/v1/team/members/${userId}`, z.null(), { method: 'DELETE' }),
    onSuccess: () => invalidate(),
  })
}

// --- Aceptar (sin sesión) ------------------------------------------------------

const previewSchema = z.object({
  business_name: z.string(),
  email: z.string(),
  role: roleSchema,
  account_exists: z.boolean(),
})

export function useInvitationPreview(token: string) {
  return useQuery({
    queryKey: ['invitation', token],
    queryFn: () => apiRequest(`/api/v1/invitations/lookup?token=${encodeURIComponent(token)}`, previewSchema),
    enabled: Boolean(token),
    retry: false,
  })
}

export function useAcceptInvitation() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (body: { token: string; password: string; full_name?: string }) =>
      apiRequest('/api/v1/invitations/accept', meSchema, { method: 'POST', body }),
    onSuccess: (me) => {
      queryClient.clear()
      queryClient.setQueryData(meQueryKey, me)
    },
  })
}

export const roleLabels = { owner: 'Propietario', admin: 'Administrador', employee: 'Empleado' } as const
