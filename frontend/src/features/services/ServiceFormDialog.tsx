import { zodResolver } from '@hookform/resolvers/zod'
import { useMemo, useState } from 'react'
import { Controller, useForm } from 'react-hook-form'
import { toast } from 'sonner'
import { z } from 'zod'
import { FormField } from '@/components/form-field'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Switch } from '@/components/ui/switch'
import { Textarea } from '@/components/ui/textarea'
import { useVocabulary } from '@/features/auth/api'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { applyServerErrors } from '@/shared/forms/server-errors'
import { inputToMinor, minorToInput } from '@/shared/lib/money'
import { type Service, useSaveService } from './api'

function buildSchema(currency: string) {
  return z.object({
    name: z.string().trim().min(1, 'Campo obligatorio').max(120, 'Máximo 120 caracteres'),
    description: z.string().max(1000, 'Máximo 1000 caracteres'),
    price: z.string().refine((v) => inputToMinor(v, currency) !== null, 'Importe no válido'),
    duration_minutes: z.coerce
      .number<string>()
      .int()
      .min(5, 'Mínimo 5 minutos')
      .max(720, 'Máximo 720 minutos'),
    buffer_minutes: z.coerce
      .number<string>()
      .int()
      .min(0, 'No puede ser negativo')
      .max(240, 'Máximo 240 minutos'),
    is_active: z.boolean(),
  })
}
type FormInput = z.input<ReturnType<typeof buildSchema>>
type FormOutput = z.output<ReturnType<typeof buildSchema>>

type Props = {
  open: boolean
  onOpenChange: (open: boolean) => void
  service: Service | null
  currency: string
}

export function ServiceFormDialog({ open, onOpenChange, service, currency }: Props) {
  const v = useVocabulary()
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[90svh] overflow-y-auto sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>{service ? v.editService : v.newService}</DialogTitle>
          <DialogDescription>Lo que verán tus clientes al reservar.</DialogDescription>
        </DialogHeader>
        {/* Se monta de nuevo en cada apertura: el formulario empieza siempre limpio. */}
        {open && <ServiceForm service={service} currency={currency} onDone={() => onOpenChange(false)} />}
      </DialogContent>
    </Dialog>
  )
}

function ServiceForm({
  service,
  currency,
  onDone,
}: {
  service: Service | null
  currency: string
  onDone: () => void
}) {
  const save = useSaveService()
  const v = useVocabulary()
  const [formError, setFormError] = useState<string | null>(null)
  const schema = useMemo(() => buildSchema(currency), [currency])

  const {
    register,
    handleSubmit,
    setError,
    control,
    formState: { errors, isSubmitting },
  } = useForm<FormInput, unknown, FormOutput>({
    resolver: zodResolver(schema),
    defaultValues: {
      name: service?.name ?? '',
      description: service?.description ?? '',
      price: service ? minorToInput(service.price_cents, currency) : '',
      duration_minutes: String(service?.duration_minutes ?? 30),
      buffer_minutes: String(service?.buffer_minutes ?? 0),
      is_active: service?.is_active ?? true,
    },
  })

  const onSubmit = handleSubmit(async ({ price, ...values }) => {
    setFormError(null)
    try {
      await save.mutateAsync({
        ...(service ? { id: service.id } : {}),
        ...values,
        price_cents: inputToMinor(price, currency) ?? 0,
      })
      toast.success(service ? v.serviceUpdated : v.serviceCreated)
      onDone()
    } catch (error) {
      setFormError(
        applyServerErrors(error, setError, [
          'name',
          'description',
          'duration_minutes',
          'buffer_minutes',
          'is_active',
        ]),
      )
    }
  })

  return (
    <form onSubmit={onSubmit} noValidate className="grid gap-4">
      <FormAlert message={formError} />
      <FormField label="Nombre" error={errors.name?.message}>
        <Input placeholder={v.courts ? 'Fútbol 5' : 'Corte clásico'} {...register('name')} />
      </FormField>
      <FormField label="Descripción (opcional)" error={errors.description?.message}>
        <Textarea rows={3} {...register('description')} />
      </FormField>
      <div className="grid gap-4 sm:grid-cols-3">
        <FormField label={`Precio (${currency})`} error={errors.price?.message}>
          <Input inputMode="decimal" placeholder="0.00" {...register('price')} />
        </FormField>
        <FormField label="Duración (min)" error={errors.duration_minutes?.message}>
          <Input type="number" min={5} max={720} step={5} {...register('duration_minutes')} />
        </FormField>
        <FormField
          label="Limpieza (min)"
          error={errors.buffer_minutes?.message}
          hint={
            v.courts ? 'Tiempo entre partidos (cambio de equipos).' : 'Bloquea la agenda tras el servicio.'
          }
        >
          <Input type="number" min={0} max={240} step={5} {...register('buffer_minutes')} />
        </FormField>
      </div>
      <Controller
        control={control}
        name="is_active"
        render={({ field }) => (
          <div className="flex items-center gap-3">
            <Switch id="service-active" checked={field.value} onCheckedChange={field.onChange} />
            <Label htmlFor="service-active">Disponible para reservar</Label>
          </div>
        )}
      />
      <DialogFooter>
        <Button type="button" variant="outline" onClick={onDone}>
          Cancelar
        </Button>
        <Button type="submit" disabled={isSubmitting}>
          {isSubmitting ? 'Guardando…' : 'Guardar'}
        </Button>
      </DialogFooter>
    </form>
  )
}
