import { zodResolver } from '@hookform/resolvers/zod'
import { Mail, Trash2, UserPlus } from 'lucide-react'
import { useState } from 'react'
import { useForm } from 'react-hook-form'
import { Link } from 'react-router'
import { toast } from 'sonner'
import { z } from 'zod'
import { ConfirmDialog } from '@/components/confirm-dialog'
import { FormField } from '@/components/form-field'
import { NativeSelect } from '@/components/native-select'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { useMe, useVocabulary } from '@/features/auth/api'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { useBilling } from '@/features/billing/api'
import { PlanLimitLink } from '@/features/billing/PlanLimitLink'
import { useEmployees } from '@/features/employees/api'
import { ApiError } from '@/shared/api/client'
import { applyServerErrors } from '@/shared/forms/server-errors'
import { formatDateTime } from '@/shared/lib/datetime'
import {
  type Member,
  roleLabels as baseRoleLabels,
  useInvitations,
  useInvite,
  useMembers,
  useRemoveMember,
  useRevokeInvitation,
} from './api'
import { usePageTitle } from '@/shared/lib/use-page-title'

const inviteSchema = z.object({
  email: z.string().trim().min(1, 'Introduce un email').email('Email no válido'),
  role: z.enum(['admin', 'employee']),
  employee_id: z.string(),
})
type InviteValues = z.infer<typeof inviteSchema>

export function TeamPage() {
  usePageTitle('Equipo')
  const { data: me } = useMe()
  const myRole = me?.tenant?.role
  const v = useVocabulary()
  const roleLabels = { ...baseRoleLabels, employee: v.employeeRole }
  const { data: members, isPending, isError } = useMembers()
  const { data: invitations = [] } = useInvitations()
  const remove = useRemoveMember()
  const revoke = useRevokeInvitation()
  const [toRemove, setToRemove] = useState<Member | null>(null)

  // Mismas reglas que el backend: el propietario no se retira, un admin no retira admins, nadie a sí mismo.
  const canRemove = (m: Member) =>
    m.user_id !== me?.user.id && m.role !== 'owner' && !(myRole === 'admin' && m.role === 'admin')

  const confirmRemove = async () => {
    if (!toRemove) return
    try {
      await remove.mutateAsync(toRemove.user_id)
      toast.success(`${toRemove.full_name} ya no forma parte del equipo`)
    } catch (err) {
      toast.error(err instanceof ApiError ? err.message : 'No se pudo retirar')
    } finally {
      setToRemove(null)
    }
  }

  return (
    <div className="mx-auto grid max-w-3xl gap-6">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight">Equipo</h1>
        <p className="text-sm text-muted-foreground">
          {v.courts
            ? 'Quién entra al panel. Recepción ve y gestiona todas las reservas, pero no el catálogo ni el equipo.'
            : 'Quién entra al panel. Los empleados con cuenta ven y gestionan solo su propia agenda.'}
        </p>
      </div>

      <InviteCard canInviteAdmins={myRole === 'owner'} />

      {invitations.length > 0 && (
        <Card>
          <CardHeader>
            <CardTitle>Invitaciones pendientes</CardTitle>
          </CardHeader>
          <CardContent>
            <ul className="-mx-2 divide-y">
              {invitations.map((inv) => (
                <li key={inv.id} className="flex flex-wrap items-center gap-x-3 gap-y-1 px-2 py-2 text-sm">
                  <Mail aria-hidden="true" className="size-4 text-muted-foreground" />
                  <span className="min-w-0 flex-1 truncate font-medium">{inv.email}</span>
                  <Badge variant="outline">{roleLabels[inv.role]}</Badge>
                  {inv.employee_name && (
                    <span className="text-muted-foreground">Ficha: {inv.employee_name}</span>
                  )}
                  <span className="text-xs text-muted-foreground">
                    caduca {formatDateTime(inv.expires_at, Intl.DateTimeFormat().resolvedOptions().timeZone)}
                  </span>
                  <Button
                    variant="ghost"
                    size="sm"
                    disabled={revoke.isPending}
                    onClick={() =>
                      revoke.mutate(inv.id, { onSuccess: () => toast.success('Invitación anulada') })
                    }
                  >
                    Anular
                  </Button>
                </li>
              ))}
            </ul>
          </CardContent>
        </Card>
      )}

      <Card>
        <CardHeader>
          <CardTitle>Miembros</CardTitle>
        </CardHeader>
        <CardContent>
          {isError && <FormAlert message="No se pudo cargar el equipo." />}
          {isPending ? (
            <p className="text-sm text-muted-foreground">Cargando…</p>
          ) : (
            <ul className="-mx-2 divide-y">
              {members?.map((m) => (
                <li key={m.user_id} className="flex flex-wrap items-center gap-x-3 gap-y-1 px-2 py-3 text-sm">
                  <div className="min-w-0 flex-1">
                    <p className="truncate font-medium">
                      {m.full_name}
                      {m.user_id === me?.user.id && <span className="text-muted-foreground"> (tú)</span>}
                    </p>
                    <p className="truncate text-muted-foreground">{m.email}</p>
                  </div>
                  <Badge variant={m.role === 'owner' ? 'default' : 'secondary'}>{roleLabels[m.role]}</Badge>
                  {m.employee_name && <span className="text-muted-foreground">Ficha: {m.employee_name}</span>}
                  {canRemove(m) && (
                    <Button
                      variant="ghost"
                      size="icon-sm"
                      aria-label={`Retirar a ${m.full_name}`}
                      onClick={() => setToRemove(m)}
                    >
                      <Trash2 aria-hidden="true" />
                    </Button>
                  )}
                </li>
              ))}
            </ul>
          )}
        </CardContent>
      </Card>

      <ConfirmDialog
        open={toRemove !== null}
        onOpenChange={(open) => !open && setToRemove(null)}
        title={`¿Retirar a ${toRemove?.full_name ?? ''} del equipo?`}
        description="Perderá el acceso al panel de inmediato. Su ficha de empleado y su historial de reservas se conservan."
        confirmLabel="Retirar"
        pendingLabel="Retirando…"
        pending={remove.isPending}
        onConfirm={confirmRemove}
      />
    </div>
  )
}

function InviteCard({ canInviteAdmins }: { canInviteAdmins: boolean }) {
  const v = useVocabulary()
  const invite = useInvite()
  const { data: employees = [] } = useEmployees()
  const [formError, setFormError] = useState<string | null>(null)
  const [submitError, setSubmitError] = useState<unknown>(null)
  const { data: billing } = useBilling()
  const noTeamAccounts = billing ? !billing.limits.team_accounts : false
  const unlinked = employees.filter((e) => e.user_id === null)
  const {
    register,
    handleSubmit,
    reset,
    setError,
    formState: { errors, isSubmitting },
  } = useForm<InviteValues>({
    resolver: zodResolver(inviteSchema),
    defaultValues: { email: '', role: 'employee', employee_id: '' },
  })

  const onSubmit = handleSubmit(async ({ email, role, employee_id }) => {
    setFormError(null)
    try {
      await invite.mutateAsync({ email, role, ...(employee_id ? { employee_id } : {}) })
      toast.success(`Invitación enviada a ${email}`)
      reset({ email: '', role: 'employee', employee_id: '' })
    } catch (error) {
      setSubmitError(error)
      setFormError(applyServerErrors(error, setError, ['email', 'role', 'employee_id']))
    }
  })

  return (
    <Card>
      <CardHeader>
        <CardTitle>Invitar a alguien</CardTitle>
        <CardDescription>
          Recibirá un email con un enlace (válido 7 días) para crear su cuenta o entrar con la que ya tenga.
        </CardDescription>
      </CardHeader>
      <CardContent>
        <form onSubmit={onSubmit} noValidate className="grid gap-4">
          {noTeamAccounts && (
            <Alert>
              <AlertDescription>
                El plan Free no incluye cuentas para tu equipo. Los miembros actuales siguen entrando con
                normalidad.
                <Link
                  to="/app/billing"
                  className="font-medium text-primary underline-offset-4 hover:underline"
                >
                  Ver planes
                </Link>
              </AlertDescription>
            </Alert>
          )}
          <FormAlert message={formError}>
            <PlanLimitLink error={submitError} />
          </FormAlert>
          <div className="grid gap-4 sm:grid-cols-[2fr_1fr]">
            <FormField label="Email" error={errors.email?.message}>
              <Input type="email" autoComplete="off" {...register('email')} />
            </FormField>
            <FormField label="Rol" error={errors.role?.message}>
              <NativeSelect defaultValue="employee" {...register('role')}>
                <option value="employee">{v.employeeRole}</option>
                {canInviteAdmins && <option value="admin">Administrador</option>}
              </NativeSelect>
            </FormField>
          </div>
          {/* Las canchas no se vinculan a cuentas. */}
          {!v.courts && (
            <FormField
              label="Vincular a la ficha de empleado (opcional)"
              error={errors.employee_id?.message}
              hint="Así verá y gestionará las reservas de esa ficha."
            >
              <NativeSelect defaultValue="" {...register('employee_id')}>
                <option value="">Sin vincular</option>
                {unlinked.map((e) => (
                  <option key={e.id} value={e.id}>
                    {e.display_name}
                  </option>
                ))}
              </NativeSelect>
            </FormField>
          )}
          <div className="flex justify-end">
            <Button type="submit" disabled={isSubmitting}>
              <UserPlus aria-hidden="true" />
              {isSubmitting ? 'Enviando…' : 'Enviar invitación'}
            </Button>
          </div>
        </form>
      </CardContent>
    </Card>
  )
}
