import { zodResolver } from '@hookform/resolvers/zod'
import { useForm } from 'react-hook-form'
import { toast } from 'sonner'
import { z } from 'zod'
import { FormField } from '@/components/form-field'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Textarea } from '@/components/ui/textarea'
import { applyServerErrors } from '@/shared/forms/server-errors'
import { type Customer, useSaveCustomer } from './api'

const schema = z.object({
  full_name: z.string().trim().min(1, 'Campo obligatorio').max(120, 'Máximo 120 caracteres'),
  email: z.union([z.literal(''), z.string().trim().email('Email no válido')]),
  phone: z.string().max(40, 'Máximo 40 caracteres'),
  notes: z.string().max(1000, 'Máximo 1000 caracteres'),
})
type Values = z.infer<typeof schema>

type Props = { open: boolean; onOpenChange: (open: boolean) => void; customer: Customer | null }

export function CustomerFormDialog({ open, onOpenChange, customer }: Props) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>{customer ? 'Editar cliente' : 'Nuevo cliente'}</DialogTitle>
        </DialogHeader>
        {open && <CustomerForm customer={customer} onDone={() => onOpenChange(false)} />}
      </DialogContent>
    </Dialog>
  )
}

function CustomerForm({ customer, onDone }: { customer: Customer | null; onDone: () => void }) {
  const save = useSaveCustomer()
  const {
    register,
    handleSubmit,
    setError,
    formState: { errors, isSubmitting },
  } = useForm<Values>({
    resolver: zodResolver(schema),
    defaultValues: {
      full_name: customer?.full_name ?? '',
      email: customer?.email ?? '',
      phone: customer?.phone ?? '',
      notes: customer?.notes ?? '',
    },
  })

  const onSubmit = handleSubmit(async (values) => {
    try {
      await save.mutateAsync({ ...(customer ? { id: customer.id } : {}), ...values })
      toast.success(customer ? 'Cliente actualizado' : 'Cliente creado')
      onDone()
    } catch (error) {
      const message = applyServerErrors(error, setError, ['full_name', 'email', 'phone', 'notes'])
      if (message) toast.error(message)
    }
  })

  return (
    <form onSubmit={onSubmit} noValidate className="grid gap-4">
      <FormField label="Nombre" error={errors.full_name?.message}>
        <Input autoComplete="off" {...register('full_name')} />
      </FormField>
      <div className="grid gap-4 sm:grid-cols-2">
        <FormField label="Teléfono" error={errors.phone?.message}>
          <Input type="tel" autoComplete="off" {...register('phone')} />
        </FormField>
        <FormField label="Email" error={errors.email?.message}>
          <Input type="email" autoComplete="off" {...register('email')} />
        </FormField>
      </div>
      <FormField label="Notas (preferencias, alergias…)" error={errors.notes?.message}>
        <Textarea rows={3} {...register('notes')} />
      </FormField>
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
