import { zodResolver } from '@hookform/resolvers/zod'
import { useState } from 'react'
import { useForm } from 'react-hook-form'
import { Link, useSearchParams } from 'react-router'
import { FormField } from '@/components/form-field'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { applyServerErrors } from '@/shared/forms/server-errors'
import { useResetPassword } from '../api'
import { AuthLayout } from '../components/AuthLayout'
import { FormAlert } from '../components/FormAlert'
import { type ResetPasswordValues, resetPasswordSchema } from '../schemas'
import { usePageTitle } from '@/shared/lib/use-page-title'

export function ResetPasswordPage() {
  usePageTitle('Nueva contraseña')
  const [params] = useSearchParams()
  const token = params.get('token') ?? ''
  const reset = useResetPassword()
  const [formError, setFormError] = useState<string | null>(null)
  const {
    register,
    handleSubmit,
    setError,
    formState: { errors, isSubmitting },
  } = useForm<ResetPasswordValues>({ resolver: zodResolver(resetPasswordSchema) })

  const loginLink = (
    <Link to="/login" className="font-medium text-primary hover:underline">
      Ir a iniciar sesión
    </Link>
  )

  if (!token) {
    return (
      <AuthLayout title="Enlace no válido" footer={loginLink}>
        <FormAlert message="El enlace está incompleto. Solicita uno nuevo desde «¿Olvidaste tu contraseña?»." />
      </AuthLayout>
    )
  }

  if (reset.isSuccess) {
    return (
      <AuthLayout title="Contraseña actualizada" footer={loginLink}>
        <FormAlert
          tone="success"
          message="Ya puedes iniciar sesión con tu nueva contraseña. Por seguridad, hemos cerrado tus sesiones abiertas."
        />
      </AuthLayout>
    )
  }

  const onSubmit = handleSubmit(async ({ new_password }) => {
    setFormError(null)
    try {
      await reset.mutateAsync({ token, new_password })
    } catch (error) {
      setFormError(applyServerErrors(error, setError, ['new_password']))
    }
  })

  return (
    <AuthLayout title="Crea una nueva contraseña" footer={loginLink}>
      <form onSubmit={onSubmit} noValidate className="grid gap-4">
        <FormAlert message={formError} />
        <FormField label="Nueva contraseña" error={errors.new_password?.message} hint="Mínimo 8 caracteres.">
          <Input type="password" autoComplete="new-password" {...register('new_password')} />
        </FormField>
        <FormField label="Repite la contraseña" error={errors.confirm_password?.message}>
          <Input type="password" autoComplete="new-password" {...register('confirm_password')} />
        </FormField>
        <Button type="submit" disabled={isSubmitting} className="w-full">
          {isSubmitting ? 'Guardando…' : 'Guardar contraseña'}
        </Button>
      </form>
    </AuthLayout>
  )
}
