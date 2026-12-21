import { zodResolver } from '@hookform/resolvers/zod'
import { Controller, useForm } from 'react-hook-form'
import { toast } from 'sonner'
import { z } from 'zod'
import { FormField } from '@/components/form-field'
import { NativeSelect } from '@/components/native-select'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Switch } from '@/components/ui/switch'
import { applyServerErrors } from '@/shared/forms/server-errors'
import { type Tenant, useUpdateTenant } from './api'

const INTERVALS = [5, 10, 15, 20, 30, 60]
const MIN_ADVANCE = [
  { value: 0, label: 'Sin antelación' },
  { value: 15, label: '15 minutos' },
  { value: 30, label: '30 minutos' },
  { value: 60, label: '1 hora' },
  { value: 120, label: '2 horas' },
  { value: 240, label: '4 horas' },
  { value: 720, label: '12 horas' },
  { value: 1440, label: '1 día' },
  { value: 2880, label: '2 días' },
]

const schema = z.object({
  slot_interval_minutes: z.coerce.number<string>(),
  min_advance_minutes: z.coerce.number<string>(),
  max_advance_days: z.coerce
    .number<string>()
    .int('Número entero')
    .min(1, 'Mínimo 1 día')
    .max(365, 'Máximo 365 días'),
  require_booking_approval: z.boolean(),
})
type FormInput = z.input<typeof schema>
type FormOutput = z.output<typeof schema>

export function BookingSettingsCard({ tenant, canEdit }: { tenant: Tenant; canEdit: boolean }) {
  const update = useUpdateTenant()
  const {
    register,
    handleSubmit,
    setError,
    reset,
    control,
    formState: { errors, isSubmitting, isDirty },
  } = useForm<FormInput, unknown, FormOutput>({
    resolver: zodResolver(schema),
    defaultValues: {
      slot_interval_minutes: String(tenant.slot_interval_minutes),
      min_advance_minutes: String(tenant.min_advance_minutes),
      max_advance_days: String(tenant.max_advance_days),
      require_booking_approval: tenant.require_booking_approval,
    },
  })

  const onSubmit = handleSubmit(async (values) => {
    try {
      const saved = await update.mutateAsync(values)
      reset({
        slot_interval_minutes: String(saved.slot_interval_minutes),
        min_advance_minutes: String(saved.min_advance_minutes),
        max_advance_days: String(saved.max_advance_days),
        require_booking_approval: saved.require_booking_approval,
      })
      toast.success('Configuración de reservas guardada')
    } catch (error) {
      const message = applyServerErrors(error, setError, [
        'slot_interval_minutes',
        'min_advance_minutes',
        'max_advance_days',
      ])
      if (message) toast.error(message)
    }
  })

  // Si el valor guardado no está en la lista (p. ej. puesto por API), se muestra igualmente.
  const minAdvanceOptions = MIN_ADVANCE.some((o) => o.value === tenant.min_advance_minutes)
    ? MIN_ADVANCE
    : [...MIN_ADVANCE, { value: tenant.min_advance_minutes, label: `${tenant.min_advance_minutes} minutos` }]

  return (
    <Card>
      <CardHeader>
        <CardTitle>Reservas</CardTitle>
        <CardDescription>Cómo y con cuánta antelación pueden reservar tus clientes.</CardDescription>
      </CardHeader>
      <CardContent>
        <form onSubmit={onSubmit} noValidate className="grid gap-4">
          <fieldset disabled={!canEdit} className="grid gap-4 sm:grid-cols-3">
            <FormField
              label="Horas de inicio cada"
              error={errors.slot_interval_minutes?.message}
              hint="Con 15 min: 9:00, 9:15, 9:30…"
            >
              <NativeSelect
                defaultValue={String(tenant.slot_interval_minutes)}
                {...register('slot_interval_minutes')}
              >
                {INTERVALS.map((m) => (
                  <option key={m} value={m}>
                    {m} minutos
                  </option>
                ))}
              </NativeSelect>
            </FormField>
            <FormField label="Antelación mínima" error={errors.min_advance_minutes?.message}>
              <NativeSelect
                defaultValue={String(tenant.min_advance_minutes)}
                {...register('min_advance_minutes')}
              >
                {minAdvanceOptions.map((o) => (
                  <option key={o.value} value={o.value}>
                    {o.label}
                  </option>
                ))}
              </NativeSelect>
            </FormField>
            <FormField label="Reservar hasta (días vista)" error={errors.max_advance_days?.message}>
              <Input type="number" min={1} max={365} {...register('max_advance_days')} />
            </FormField>
          </fieldset>
          <Controller
            control={control}
            name="require_booking_approval"
            render={({ field }) => (
              <div className="flex items-start gap-3">
                <Switch
                  id="require-approval"
                  checked={field.value}
                  disabled={!canEdit}
                  onCheckedChange={field.onChange}
                />
                <div className="grid gap-0.5">
                  <Label htmlFor="require-approval">Confirmar las reservas manualmente</Label>
                  <p className="text-xs text-muted-foreground">
                    Las reservas nuevas quedarán pendientes hasta que las confirmes. Mientras, el hueco queda
                    reservado.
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
