import { zodResolver } from '@hookform/resolvers/zod'
import { useState } from 'react'
import { Controller, useForm } from 'react-hook-form'
import { toast } from 'sonner'
import { z } from 'zod'
import { FormField } from '@/components/form-field'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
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
import { useVocabulary } from '@/features/auth/api'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { PlanLimitLink } from '@/features/billing/PlanLimitLink'
import type { Service } from '@/features/services/api'
import { applyServerErrors } from '@/shared/forms/server-errors'
import { type Employee, useSaveEmployee } from './api'

const schema = z.object({
  display_name: z.string().trim().min(1, 'Campo obligatorio').max(120, 'Máximo 120 caracteres'),
  email: z.union([z.literal(''), z.string().trim().email('Email no válido')]),
  phone: z.string().max(40, 'Máximo 40 caracteres'),
  is_active: z.boolean(),
  service_ids: z.array(z.string()),
})
type Values = z.infer<typeof schema>

type Props = {
  open: boolean
  onOpenChange: (open: boolean) => void
  employee: Employee | null
  services: Service[]
  branchId: string
}

export function EmployeeFormDialog({ open, onOpenChange, employee, services, branchId }: Props) {
  const v = useVocabulary()
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[90svh] overflow-y-auto sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>{employee ? v.editResource : v.newResource}</DialogTitle>
          <DialogDescription>{v.resourceDialogHint}</DialogDescription>
        </DialogHeader>
        {/* Se monta de nuevo en cada apertura: el formulario empieza siempre limpio. */}
        {open && (
          <EmployeeForm
            employee={employee}
            services={services}
            branchId={branchId}
            onDone={() => onOpenChange(false)}
          />
        )}
      </DialogContent>
    </Dialog>
  )
}

function EmployeeForm({
  employee,
  services,
  branchId,
  onDone,
}: Omit<Props, 'open' | 'onOpenChange'> & { onDone: () => void }) {
  const save = useSaveEmployee()
  const v = useVocabulary()
  const [formError, setFormError] = useState<string | null>(null)
  const [submitError, setSubmitError] = useState<unknown>(null)
  const {
    register,
    handleSubmit,
    setError,
    control,
    formState: { errors, isSubmitting },
  } = useForm<Values>({
    resolver: zodResolver(schema),
    defaultValues: {
      display_name: employee?.display_name ?? '',
      email: employee?.email ?? '',
      phone: employee?.phone ?? '',
      is_active: employee?.is_active ?? true,
      service_ids: employee?.service_ids ?? [],
    },
  })

  const onSubmit = handleSubmit(async (values) => {
    setFormError(null)
    try {
      await save.mutateAsync({ ...(employee ? { id: employee.id } : {}), branch_id: branchId, ...values })
      toast.success(employee ? v.resourceUpdated : v.resourceAdded)
      onDone()
    } catch (error) {
      setSubmitError(error)
      setFormError(applyServerErrors(error, setError, ['display_name', 'email', 'phone', 'service_ids']))
    }
  })

  return (
    <form onSubmit={onSubmit} noValidate className="grid gap-4">
      <FormAlert message={formError}>
        <PlanLimitLink error={submitError} />
      </FormAlert>
      <FormField label="Nombre visible" error={errors.display_name?.message}>
        <Input placeholder={v.courts ? 'Cancha 1' : 'Luis'} {...register('display_name')} />
      </FormField>
      {/* Una cancha no tiene email ni teléfono propios. */}
      {!v.courts && (
        <div className="grid gap-4 sm:grid-cols-2">
          <FormField label="Email (opcional)" error={errors.email?.message}>
            <Input type="email" autoComplete="off" {...register('email')} />
          </FormField>
          <FormField label="Teléfono (opcional)" error={errors.phone?.message}>
            <Input type="tel" autoComplete="off" {...register('phone')} />
          </FormField>
        </div>
      )}

      <Controller
        control={control}
        name="service_ids"
        render={({ field }) => (
          <fieldset className="grid gap-2">
            <legend className="mb-1 text-sm font-medium">{v.resourceServices}</legend>
            {services.length === 0 ? (
              <p className="text-sm text-muted-foreground">{v.firstServiceNeeded}</p>
            ) : (
              <div className="grid gap-2 sm:grid-cols-2">
                {services.map((service) => {
                  const id = `svc-${service.id}`
                  const checked = field.value.includes(service.id)
                  return (
                    <div key={service.id} className="flex items-center gap-2">
                      <Checkbox
                        id={id}
                        checked={checked}
                        onCheckedChange={(on) =>
                          field.onChange(
                            on ? [...field.value, service.id] : field.value.filter((v) => v !== service.id),
                          )
                        }
                      />
                      <Label htmlFor={id} className="font-normal">
                        {service.name}
                        {!service.is_active && <span className="text-muted-foreground"> (inactivo)</span>}
                      </Label>
                    </div>
                  )
                })}
              </div>
            )}
            {errors.service_ids?.message && (
              <p className="text-xs font-medium text-destructive">{errors.service_ids.message}</p>
            )}
          </fieldset>
        )}
      />

      <Controller
        control={control}
        name="is_active"
        render={({ field }) => (
          <div className="flex items-center gap-3">
            <Switch id="employee-active" checked={field.value} onCheckedChange={field.onChange} />
            <Label htmlFor="employee-active">Activo (recibe reservas)</Label>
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
