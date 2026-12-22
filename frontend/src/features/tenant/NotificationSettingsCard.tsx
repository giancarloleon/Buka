import { zodResolver } from '@hookform/resolvers/zod'
import { Controller, useForm, useWatch } from 'react-hook-form'
import { Link } from 'react-router'
import { toast } from 'sonner'
import { z } from 'zod'
import { FormField } from '@/components/form-field'
import { NativeSelect } from '@/components/native-select'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Label } from '@/components/ui/label'
import { Switch } from '@/components/ui/switch'
import { useBilling } from '@/features/billing/api'
import { applyServerErrors } from '@/shared/forms/server-errors'
import { type Tenant, useUpdateTenant } from './api'

const REMINDER_HOURS = [1, 2, 3, 6, 12, 24, 48, 72]

function hoursLabel(hours: number) {
  if (hours === 24) return '1 día antes'
  if (hours % 24 === 0) return `${hours / 24} días antes`
  return hours === 1 ? '1 hora antes' : `${hours} horas antes`
}

const schema = z.object({
  reminders_enabled: z.boolean(),
  reminder_hours_before: z.coerce.number<string>().int().min(1).max(72),
  notify_team: z.boolean(),
})
type FormInput = z.input<typeof schema>
type FormOutput = z.output<typeof schema>

function toForm(tenant: Tenant): FormInput {
  return {
    reminders_enabled: tenant.reminders_enabled,
    reminder_hours_before: String(tenant.reminder_hours_before),
    notify_team: tenant.notify_team,
  }
}

export function NotificationSettingsCard({ tenant, canEdit }: { tenant: Tenant; canEdit: boolean }) {
  const update = useUpdateTenant()
  // Solo quien puede editar ve el plan (la API lo reserva a propietario y administradores).
  const { data: billing } = useBilling(canEdit)
  const noReminders = billing ? !billing.limits.reminders : false
  const {
    register,
    handleSubmit,
    setError,
    reset,
    control,
    formState: { errors, isSubmitting, isDirty },
  } = useForm<FormInput, unknown, FormOutput>({
    resolver: zodResolver(schema),
    defaultValues: toForm(tenant),
  })
  const remindersEnabled = useWatch({ control, name: 'reminders_enabled' })

  const onSubmit = handleSubmit(async (values) => {
    try {
      reset(toForm(await update.mutateAsync(values)))
      toast.success('Notificaciones guardadas')
    } catch (error) {
      const message = applyServerErrors(error, setError, ['reminder_hours_before'])
      if (message) toast.error(message)
    }
  })

  // Si el valor guardado no está en la lista (p. ej. puesto por API), se muestra igualmente.
  const hourOptions = REMINDER_HOURS.includes(tenant.reminder_hours_before)
    ? REMINDER_HOURS
    : [...REMINDER_HOURS, tenant.reminder_hours_before].sort((a, b) => a - b)

  return (
    <Card>
      <CardHeader>
        <CardTitle>Notificaciones</CardTitle>
        <CardDescription>
          Correos automáticos sobre las reservas. Los clientes los reciben si dejaron su email: confirmación,
          cambios de hora y cancelaciones.
        </CardDescription>
      </CardHeader>
      <CardContent>
        <form onSubmit={onSubmit} noValidate aria-label="Notificaciones" className="grid gap-5">
          <Controller
            control={control}
            name="reminders_enabled"
            render={({ field }) => (
              <div className="flex items-start gap-3">
                <Switch
                  id="reminders-enabled"
                  checked={field.value}
                  disabled={!canEdit}
                  onCheckedChange={field.onChange}
                />
                <div className="grid gap-0.5">
                  <Label htmlFor="reminders-enabled">Recordatorio al cliente antes de la cita</Label>
                  <p className="text-xs text-muted-foreground">
                    Incluye el enlace para cancelar si no puede venir, así el hueco queda libre.
                  </p>
                  {noReminders && (
                    <p className="text-xs text-muted-foreground">
                      Tu plan actual no envía recordatorios: son parte de Pro.{' '}
                      <Link
                        to="/app/billing"
                        className="font-medium text-primary underline-offset-4 hover:underline"
                      >
                        Ver planes
                      </Link>
                    </p>
                  )}
                </div>
              </div>
            )}
          />
          <fieldset disabled={!canEdit || !remindersEnabled} className="max-w-xs">
            <FormField label="Enviar el recordatorio" error={errors.reminder_hours_before?.message}>
              <NativeSelect
                defaultValue={String(tenant.reminder_hours_before)}
                {...register('reminder_hours_before')}
              >
                {hourOptions.map((h) => (
                  <option key={h} value={h}>
                    {hoursLabel(h)}
                  </option>
                ))}
              </NativeSelect>
            </FormField>
          </fieldset>
          <Controller
            control={control}
            name="notify_team"
            render={({ field }) => (
              <div className="flex items-start gap-3">
                <Switch
                  id="notify-team"
                  checked={field.value}
                  disabled={!canEdit}
                  onCheckedChange={field.onChange}
                />
                <div className="grid gap-0.5">
                  <Label htmlFor="notify-team">Avisar al equipo de las reservas online</Label>
                  <p className="text-xs text-muted-foreground">
                    Cuando un cliente reserva o cancela desde tu página pública, se avisa al propietario, a
                    los administradores y al profesional de la cita.
                  </p>
                </div>
              </div>
            )}
          />
          {canEdit && (
            <div className="flex justify-end">
              <Button type="submit" disabled={!isDirty || isSubmitting}>
                {isSubmitting ? 'Guardando…' : 'Guardar'}
              </Button>
            </div>
          )}
        </form>
      </CardContent>
    </Card>
  )
}
