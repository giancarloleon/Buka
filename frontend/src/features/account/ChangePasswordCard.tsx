import { zodResolver } from '@hookform/resolvers/zod'
import { useForm } from 'react-hook-form'
import { toast } from 'sonner'
import { FormField } from '@/components/form-field'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { type ChangePasswordValues, changePasswordSchema } from '@/features/auth/schemas'
import { applyServerErrors } from '@/shared/forms/server-errors'
import { useChangePassword } from './api'

export function ChangePasswordCard() {
  const change = useChangePassword()
  const {
    register,
    handleSubmit,
    setError,
    reset,
    formState: { errors, isSubmitting },
  } = useForm<ChangePasswordValues>({
    resolver: zodResolver(changePasswordSchema),
    defaultValues: { current_password: '', new_password: '', confirm_password: '' },
  })

  const onSubmit = handleSubmit(async ({ current_password, new_password }) => {
    try {
      await change.mutateAsync({ current_password, new_password })
      reset()
      toast.success('Contraseña cambiada. Hemos cerrado tus otras sesiones.')
    } catch (error) {
      const message = applyServerErrors(error, setError, ['current_password', 'new_password'])
      if (message) toast.error(message)
    }
  })

  return (
    <Card>
      <CardHeader>
        <CardTitle>Contraseña</CardTitle>
        <CardDescription>Al cambiarla se cierran tus sesiones en otros dispositivos.</CardDescription>
      </CardHeader>
      <CardContent>
        <form onSubmit={onSubmit} noValidate aria-label="Cambiar contraseña" className="grid max-w-sm gap-4">
          <FormField label="Contraseña actual" error={errors.current_password?.message}>
            <Input type="password" autoComplete="current-password" {...register('current_password')} />
          </FormField>
          <FormField
            label="Nueva contraseña"
            error={errors.new_password?.message}
            hint="Mínimo 8 caracteres."
          >
            <Input type="password" autoComplete="new-password" {...register('new_password')} />
          </FormField>
          <FormField label="Repite la nueva contraseña" error={errors.confirm_password?.message}>
            <Input type="password" autoComplete="new-password" {...register('confirm_password')} />
          </FormField>
          <div>
            <Button type="submit" disabled={isSubmitting}>
              {isSubmitting ? 'Guardando…' : 'Cambiar contraseña'}
            </Button>
          </div>
        </form>
      </CardContent>
    </Card>
  )
}
