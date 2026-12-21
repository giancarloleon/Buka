import { zodResolver } from '@hookform/resolvers/zod'
import { useState } from 'react'
import { useForm } from 'react-hook-form'
import { Link, useLocation, useNavigate } from 'react-router'
import { FormField } from '@/components/form-field'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { applyServerErrors } from '@/shared/forms/server-errors'
import { ApiError } from '@/shared/api/client'
import { useLogin, useLoginTwoFactor } from '../api'
import { AuthLayout } from '../components/AuthLayout'
import { FormAlert } from '../components/FormAlert'
import { type LoginValues, type TwoFactorCodeValues, loginSchema, twoFactorCodeSchema } from '../schemas'
import { usePageTitle } from '@/shared/lib/use-page-title'

export function LoginPage() {
  usePageTitle('Iniciar sesión')
  const navigate = useNavigate()
  const location = useLocation()
  const login = useLogin()
  // La contraseña es correcta pero la cuenta tiene 2FA: se pide el código.
  const [needsCode, setNeedsCode] = useState(false)
  const [formError, setFormError] = useState<string | null>(null)
  const {
    register,
    handleSubmit,
    setError,
    formState: { errors, isSubmitting },
  } = useForm<LoginValues>({ resolver: zodResolver(loginSchema) })

  // Tras iniciar sesión se vuelve a la página protegida que se intentaba abrir.
  const from = (location.state as { from?: string } | null)?.from ?? '/app'

  const onSubmit = handleSubmit(async (values) => {
    setFormError(null)
    try {
      const result = await login.mutateAsync(values)
      if (result.kind === 'two_factor') {
        setNeedsCode(true)
        return
      }
      navigate(from, { replace: true })
    } catch (error) {
      setFormError(applyServerErrors(error, setError, ['email', 'password']))
    }
  })

  if (needsCode) {
    return (
      <TwoFactorStep
        onDone={() => navigate(from, { replace: true })}
        onRestart={(message) => {
          setNeedsCode(false)
          setFormError(message)
        }}
      />
    )
  }

  return (
    <AuthLayout
      title="Inicia sesión"
      description="Gestiona las reservas de tu negocio."
      footer={
        <>
          ¿No tienes cuenta?{' '}
          <Link to="/register" className="font-medium text-primary hover:underline">
            Registra tu negocio
          </Link>
        </>
      }
    >
      <form onSubmit={onSubmit} noValidate className="grid gap-4">
        <FormAlert message={formError} />
        <FormField label="Email" error={errors.email?.message}>
          <Input type="email" autoComplete="email" {...register('email')} />
        </FormField>
        <FormField label="Contraseña" error={errors.password?.message}>
          <Input type="password" autoComplete="current-password" {...register('password')} />
        </FormField>
        <div className="-mt-2 text-right text-sm">
          <Link to="/forgot-password" className="text-primary hover:underline">
            ¿Olvidaste tu contraseña?
          </Link>
        </div>
        <Button type="submit" disabled={isSubmitting} className="w-full">
          {isSubmitting ? 'Entrando…' : 'Entrar'}
        </Button>
      </form>
    </AuthLayout>
  )
}

/** Segundo paso: el código de la app de autenticación o uno de recuperación. */
function TwoFactorStep({ onDone, onRestart }: { onDone: () => void; onRestart: (message: string) => void }) {
  const verify = useLoginTwoFactor()
  const [useRecovery, setUseRecovery] = useState(false)
  const [formError, setFormError] = useState<string | null>(null)
  const {
    register,
    handleSubmit,
    setError,
    formState: { errors, isSubmitting },
  } = useForm<TwoFactorCodeValues>({
    resolver: zodResolver(twoFactorCodeSchema),
    defaultValues: { code: '' },
  })

  const onSubmit = handleSubmit(async ({ code }) => {
    setFormError(null)
    try {
      await verify.mutateAsync(code)
      onDone()
    } catch (error) {
      // 400: el login a medias caducó o hubo demasiados intentos; vuelta a la contraseña.
      if (error instanceof ApiError && error.status === 400) {
        onRestart(error.message)
        return
      }
      setFormError(applyServerErrors(error, setError, ['code']))
    }
  })

  return (
    <AuthLayout
      title="Verificación en dos pasos"
      description={
        useRecovery
          ? 'Escribe uno de tus códigos de recuperación. Cada código sirve una sola vez.'
          : 'Escribe el código de 6 dígitos de tu app de autenticación.'
      }
      footer={
        <button
          type="button"
          className="font-medium text-primary hover:underline"
          onClick={() => onRestart('')}
        >
          Volver a iniciar sesión
        </button>
      }
    >
      <form onSubmit={onSubmit} noValidate aria-label="Código de verificación" className="grid gap-4">
        <FormAlert message={formError} />
        <FormField label={useRecovery ? 'Código de recuperación' : 'Código'} error={errors.code?.message}>
          <Input
            autoComplete="one-time-code"
            autoFocus
            {...(useRecovery
              ? { autoCapitalize: 'none', spellCheck: false }
              : { inputMode: 'numeric' as const })}
            {...register('code')}
          />
        </FormField>
        <Button type="submit" disabled={isSubmitting} className="w-full">
          {isSubmitting ? 'Comprobando…' : 'Verificar'}
        </Button>
        <button
          type="button"
          className="text-sm text-primary hover:underline"
          onClick={() => setUseRecovery((v) => !v)}
        >
          {useRecovery ? 'Usar el código de la app' : '¿No tienes el móvil? Usa un código de recuperación'}
        </button>
      </form>
    </AuthLayout>
  )
}
