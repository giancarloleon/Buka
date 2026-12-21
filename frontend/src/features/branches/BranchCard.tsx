import { zodResolver } from '@hookform/resolvers/zod'
import { useEffect } from 'react'
import { useForm } from 'react-hook-form'
import { toast } from 'sonner'
import { z } from 'zod'
import { FormField } from '@/components/form-field'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { applyServerErrors } from '@/shared/forms/server-errors'
import { type Branch, useUpdateBranch } from './api'

const schema = z.object({
  address: z.string().max(300, 'Máximo 300 caracteres'),
  phone: z.string().max(40, 'Máximo 40 caracteres'),
})
type Values = z.infer<typeof schema>

/** Datos de contacto del local, visibles después en la página pública. */
export function BranchCard({ branch, canEdit }: { branch: Branch; canEdit: boolean }) {
  const update = useUpdateBranch()
  const {
    register,
    handleSubmit,
    reset,
    setError,
    formState: { errors, isSubmitting, isDirty },
  } = useForm<Values>({ resolver: zodResolver(schema) })

  useEffect(() => {
    reset({ address: branch.address ?? '', phone: branch.phone ?? '' })
  }, [branch, reset])

  const onSubmit = handleSubmit(async (values) => {
    try {
      await update.mutateAsync({ id: branch.id, ...values })
      toast.success('Datos del local guardados')
    } catch (error) {
      const message = applyServerErrors(error, setError, ['address', 'phone'])
      if (message) toast.error(message)
    }
  })

  return (
    <Card>
      <CardHeader>
        <CardTitle>Local</CardTitle>
        <CardDescription>Dirección y teléfono que verán tus clientes.</CardDescription>
      </CardHeader>
      <CardContent>
        <form onSubmit={onSubmit} noValidate className="grid gap-4">
          <fieldset disabled={!canEdit} className="grid gap-4 sm:grid-cols-2">
            <FormField label="Dirección" error={errors.address?.message}>
              <Input autoComplete="street-address" {...register('address')} />
            </FormField>
            <FormField label="Teléfono" error={errors.phone?.message}>
              <Input type="tel" autoComplete="tel" {...register('phone')} />
            </FormField>
          </fieldset>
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
