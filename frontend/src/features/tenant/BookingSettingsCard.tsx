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

const CHANGE_DEADLINE = [
  { value: 0, label: 'Hasta que empiece la cita' },
  { value: 1, label: 'Hasta 1 hora antes' },
  { value: 2, label: 'Hasta 2 horas antes' },
  { value: 4, label: 'Hasta 4 horas antes' },
  { value: 12, label: 'Hasta 12 horas antes' },
  { value: 24, label: 'Hasta 1 día antes' },
  { value: 48, label: 'Hasta 2 días antes' },
  { value: 72, label: 'Hasta 3 días antes' },
]
const MAX_RESCHEDULES = [
  { value: 0, label: 'No permitir' },
  { value: 1, label: '1 vez' },
  { value: 2, label: '2 veces' },
  { value: 3, label: '3 veces' },
  { value: 5, label: '5 veces' },
]

/** Opciones de una lista, más el valor guardado si no está en ella (p. ej. puesto por API). */
function withCurrent(options: { value: number; label: string }[], current: number, unit: string) {
  return options.some((o) => o.value === current)
    ? options
    : [...options, { value: current, label: `${current} ${unit}` }]
}

const schema = z.object({
  slot_interval_minutes: z.coerce.number<string>(),
  min_advance_minutes: z.coerce.number<string>(),
  max_advance_days: z.coerce
    .number<string>()
    .int('Número entero')
    .min(1, 'Mínimo 1 día')
    .max(365, 'Máximo 365 días'),
  require_booking_approval: z.boolean(),
  customer_change_min_hours: z.coerce.number<string>(),
  customer_max_reschedules: z.coerce.number<string>(),
  max_public_slots: z.coerce.number<string>().int().min(1).max(4),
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
      customer_change_min_hours: String(tenant.customer_change_min_hours),
      customer_max_reschedules: String(tenant.customer_max_reschedules),
      max_public_slots: String(tenant.max_public_slots),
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
        customer_change_min_hours: String(saved.customer_change_min_hours),
        customer_max_reschedules: String(saved.customer_max_reschedules),
        max_public_slots: String(saved.max_public_slots),
      })
      toast.success('Configuración de reservas guardada')
    } catch (error) {
      const message = applyServerErrors(error, setError, [
        'slot_interval_minutes',
        'min_advance_minutes',
        'max_advance_days',
        'customer_change_min_hours',
        'customer_max_reschedules',
        'max_public_slots',
      ])
      if (message) toast.error(message)
    }
  })

  const minAdvanceOptions = withCurrent(MIN_ADVANCE, tenant.min_advance_minutes, 'minutos')
  const deadlineOptions = withCurrent(CHANGE_DEADLINE, tenant.customer_change_min_hours, 'horas antes')
  const rescheduleOptions = withCurrent(MAX_RESCHEDULES, tenant.customer_max_reschedules, 'veces')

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
          <fieldset disabled={!canEdit} className="grid gap-4 sm:grid-cols-2">
            <legend className="mb-2 text-sm font-medium">Cambios del cliente desde su enlace</legend>
            <FormField
              label="Cancelar o cambiar online"
              error={errors.customer_change_min_hours?.message}
              hint="Después, el cliente tendrá que contactar con el negocio."
            >
              <NativeSelect
                defaultValue={String(tenant.customer_change_min_hours)}
                {...register('customer_change_min_hours')}
              >
                {deadlineOptions.map((o) => (
                  <option key={o.value} value={o.value}>
                    {o.label}
                  </option>
                ))}
              </NativeSelect>
            </FormField>
            <FormField
              label="Cambios de hora por reserva"
              error={errors.customer_max_reschedules?.message}
              hint="Los cambios que hagas tú desde el panel no cuentan."
            >
              <NativeSelect
                defaultValue={String(tenant.customer_max_reschedules)}
                {...register('customer_max_reschedules')}
              >
                {rescheduleOptions.map((o) => (
                  <option key={o.value} value={o.value}>
                    {o.label}
                  </option>
                ))}
              </NativeSelect>
            </FormField>
            <FormField
              label="Horas por reserva online"
              error={errors.max_public_slots?.message}
              hint="Cuántas horas seguidas o sueltas puede elegir el cliente de una vez (p. ej. 18:00 y 19:00)."
            >
              <NativeSelect defaultValue={String(tenant.max_public_slots)} {...register('max_public_slots')}>
                {[1, 2, 3, 4].map((n) => (
                  <option key={n} value={n}>
                    {n === 1 ? '1 hora' : `Hasta ${n} horas`}
                  </option>
                ))}
              </NativeSelect>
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
