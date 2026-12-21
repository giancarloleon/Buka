import { zodResolver } from '@hookform/resolvers/zod'
import { useState } from 'react'
import { useForm } from 'react-hook-form'
import { Link } from 'react-router'
import { FormField } from '@/components/form-field'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { applyServerErrors } from '@/shared/forms/server-errors'
import { useForgotPassword } from '../api'
import { AuthLayout } from '../components/AuthLayout'
import { FormAlert } from '../components/FormAlert'
import { type ForgotPasswordValues, forgotPasswordSchema } from '../schemas'
import { usePageTitle } from '@/shared/lib/use-page-title'

export function ForgotPasswordPage() {
  usePageTitle('Recuperar contraseña')
  const forgot = useForgotPassword()
  const [formError, setFormError] = useState<string | null>(null)
  const {
    register,
    handleSubmit,
    setError,
    formState: { errors, isSubmitting },
  } = useForm<ForgotPasswordValues>({ resolver: zodResolver(forgotPasswordSchema) })

  const onSubmit = handleSubmit(async (values) => {
    setFormError(null)
    try {
      await forgot.mutateAsync(values)
    } catch (error) {
      setFormError(applyServerErrors(error, setError, ['email']))
    }
  })

  const backToLogin = (
    <Link to="/login" className="font-medium text-primary hover:underline">
      Volver a iniciar sesión
    </Link>
  )

  if (forgot.isSuccess) {
    return (
      <AuthLayout title="Revisa tu correo" footer={backToLogin}>
        {/* Mensaje idéntico exista o no la cuenta: no revela qué emails están registrados. */}
        <FormAlert tone="success" message={forgot.data.message} />
      </AuthLayout>
    )
  }

  return (
    <AuthLayout
      title="Recupera tu contraseña"
      description="Te enviaremos un enlace para crear una nueva."
      footer={backToLogin}
    >
      <form onSubmit={onSubmit} noValidate className="grid gap-4">
        <FormAlert message={formError} />
        <FormField label="Email" error={errors.email?.message}>
          <Input type="email" autoComplete="email" {...register('email')} />
        </FormField>
        <Button type="submit" disabled={isSubmitting} className="w-full">
          {isSubmitting ? 'Enviando…' : 'Enviar enlace'}
        </Button>
      </form>
    </AuthLayout>
  )
}
