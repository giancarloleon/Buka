import { zodResolver } from '@hookform/resolvers/zod'
import { useState } from 'react'
import { useForm } from 'react-hook-form'
import { useNavigate, useSearchParams } from 'react-router'
import { z } from 'zod'
import { FormField } from '@/components/form-field'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { AuthLayout } from '@/features/auth/components/AuthLayout'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { applyServerErrors } from '@/shared/forms/server-errors'
import { roleLabels, useAcceptInvitation, useInvitationPreview } from './api'

/** Página del enlace de invitación: crear cuenta (o entrar con la existente) y unirse. */
export function AcceptInvitationPage() {
  const [params] = useSearchParams()
  const token = params.get('token') ?? ''
  const { data: preview, isPending, isError } = useInvitationPreview(token)

  if (!token || isError) {
    return (
      <AuthLayout title="Invitación no válida">
        <FormAlert message="El enlace no es válido o ha caducado. Pide a quien te invitó que te envíe uno nuevo." />
      </AuthLayout>
    )
  }
  if (isPending || !preview) {
    return (
      <AuthLayout title="Invitación">
        <p className="text-sm text-muted-foreground">Cargando…</p>
      </AuthLayout>
    )
  }

  return (
    <AuthLayout
      title={`Únete a ${preview.business_name}`}
      description={`Te han invitado como ${roleLabels[preview.role].toLowerCase()} con ${preview.email}.`}
    >
      {preview.account_exists ? <ExistingAccount token={token} /> : <NewAccount token={token} />}
    </AuthLayout>
  )
}

const newSchema = z
  .object({
    full_name: z.string().trim().min(1, 'Indica tu nombre').max(120, 'Máximo 120 caracteres'),
    password: z.string().min(8, 'Mínimo 8 caracteres').max(128, 'Máximo 128 caracteres'),
    confirm: z.string(),
  })
  .refine((v) => v.password === v.confirm, { path: ['confirm'], message: 'Las contraseñas no coinciden' })
type NewValues = z.infer<typeof newSchema>

function NewAccount({ token }: { token: string }) {
  const accept = useAcceptInvitation()
  const navigate = useNavigate()
  const [formError, setFormError] = useState<string | null>(null)
  const {
    register,
    handleSubmit,
    setError,
    formState: { errors, isSubmitting },
  } = useForm<NewValues>({ resolver: zodResolver(newSchema) })

  const onSubmit = handleSubmit(async ({ full_name, password }) => {
    setFormError(null)
    try {
      await accept.mutateAsync({ token, full_name, password })
      navigate('/app', { replace: true })
    } catch (error) {
      setFormError(applyServerErrors(error, setError, ['full_name', 'password']))
    }
  })

  return (
    <form onSubmit={onSubmit} noValidate className="grid gap-4">
      <FormAlert message={formError} />
      <FormField label="Nombre completo" error={errors.full_name?.message}>
        <Input autoComplete="name" {...register('full_name')} />
      </FormField>
      <FormField label="Contraseña" error={errors.password?.message} hint="Mínimo 8 caracteres.">
        <Input type="password" autoComplete="new-password" {...register('password')} />
      </FormField>
      <FormField label="Repite la contraseña" error={errors.confirm?.message}>
        <Input type="password" autoComplete="new-password" {...register('confirm')} />
      </FormField>
      <Button type="submit" disabled={isSubmitting} className="w-full">
        {isSubmitting ? 'Creando tu cuenta…' : 'Crear cuenta y unirme'}
      </Button>
    </form>
  )
}

const existingSchema = z.object({ password: z.string().min(1, 'Introduce tu contraseña') })

function ExistingAccount({ token }: { token: string }) {
  const accept = useAcceptInvitation()
  const navigate = useNavigate()
  const [formError, setFormError] = useState<string | null>(null)
  const {
    register,
    handleSubmit,
    setError,
    formState: { errors, isSubmitting },
  } = useForm<z.infer<typeof existingSchema>>({ resolver: zodResolver(existingSchema) })

  const onSubmit = handleSubmit(async ({ password }) => {
    setFormError(null)
    try {
      await accept.mutateAsync({ token, password })
      navigate('/app', { replace: true })
    } catch (error) {
      setFormError(applyServerErrors(error, setError, ['password']))
    }
  })

  return (
    <form onSubmit={onSubmit} noValidate className="grid gap-4">
      <p className="text-sm text-muted-foreground">
        Ya tienes una cuenta: entra con tu contraseña para unirte.
      </p>
      <FormAlert message={formError} />
      <FormField label="Contraseña" error={errors.password?.message}>
        <Input type="password" autoComplete="current-password" {...register('password')} />
      </FormField>
      <Button type="submit" disabled={isSubmitting} className="w-full">
        {isSubmitting ? 'Entrando…' : 'Entrar y unirme'}
      </Button>
    </form>
  )
}
