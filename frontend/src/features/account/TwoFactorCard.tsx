import { zodResolver } from '@hookform/resolvers/zod'
import { ShieldCheck } from 'lucide-react'
import { useState } from 'react'
import { useForm } from 'react-hook-form'
import { toast } from 'sonner'
import { FormField } from '@/components/form-field'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { Skeleton } from '@/components/ui/skeleton'
import { FormAlert } from '@/features/auth/components/FormAlert'
import {
  type PasswordAndCodeValues,
  type PasswordConfirmationValues,
  type TwoFactorCodeValues,
  passwordAndCodeSchema,
  passwordConfirmationSchema,
  twoFactorCodeSchema,
} from '@/features/auth/schemas'
import { applyServerErrors } from '@/shared/forms/server-errors'
import {
  type TwoFactorSetup,
  useDisableTwoFactor,
  useEnableTwoFactor,
  useRegenerateRecoveryCodes,
  useStartTwoFactor,
  useTwoFactorStatus,
} from './api'
import { QrCode } from './QrCode'
import { RecoveryCodesList } from './RecoveryCodesList'

/**
 * Verificación en dos pasos (TOTP). Flujo de activación:
 * contraseña → QR + primer código → códigos de recuperación (se muestran una vez).
 */
export function TwoFactorCard() {
  const { data: status, isPending, isError } = useTwoFactorStatus()
  const [setup, setSetup] = useState<TwoFactorSetup | null>(null)
  const [codes, setCodes] = useState<string[] | null>(null)

  let body
  if (codes) {
    body = <RecoveryCodesList codes={codes} onDone={() => setCodes(null)} />
  } else if (isPending) {
    body = <Skeleton className="h-16 w-full" />
  } else if (isError) {
    body = <FormAlert message="No se pudo cargar la verificación en dos pasos." />
  } else if (status.enabled) {
    body = <EnabledPanel remaining={status.recovery_codes_remaining} onNewCodes={setCodes} />
  } else if (setup) {
    body = (
      <ConfirmSetupForm
        setup={setup}
        onCancel={() => setSetup(null)}
        onEnabled={(newCodes) => {
          setSetup(null)
          setCodes(newCodes)
          toast.success('Verificación en dos pasos activada. Hemos cerrado tus otras sesiones.')
        }}
      />
    )
  } else {
    body = <StartSetupForm onStarted={setSetup} />
  }

  return (
    <Card>
      <CardHeader>
        <CardTitle className="flex flex-wrap items-center gap-2">
          Verificación en dos pasos
          {status?.enabled && (
            <Badge variant="secondary">
              <ShieldCheck aria-hidden="true" /> Activada
            </Badge>
          )}
        </CardTitle>
        <CardDescription>
          Además de la contraseña, al entrar se pide un código de una app de autenticación (Google
          Authenticator, 1Password, Authy…). Así, una contraseña robada no basta para entrar.
        </CardDescription>
      </CardHeader>
      <CardContent>{body}</CardContent>
    </Card>
  )
}

function StartSetupForm({ onStarted }: { onStarted: (setup: TwoFactorSetup) => void }) {
  const start = useStartTwoFactor()
  const {
    register,
    handleSubmit,
    setError,
    formState: { errors, isSubmitting },
  } = useForm<PasswordConfirmationValues>({
    resolver: zodResolver(passwordConfirmationSchema),
    defaultValues: { password: '' },
  })

  const onSubmit = handleSubmit(async ({ password }) => {
    try {
      onStarted(await start.mutateAsync(password))
    } catch (error) {
      const message = applyServerErrors(error, setError, ['password'])
      if (message) toast.error(message)
    }
  })

  return (
    <form
      onSubmit={onSubmit}
      noValidate
      aria-label="Activar la verificación en dos pasos"
      className="grid max-w-sm gap-4"
    >
      <FormField
        label="Contraseña"
        error={errors.password?.message}
        hint="Confirma que eres tú para empezar."
      >
        <Input type="password" autoComplete="current-password" {...register('password')} />
      </FormField>
      <div>
        <Button type="submit" disabled={isSubmitting}>
          {isSubmitting ? 'Preparando…' : 'Activar'}
        </Button>
      </div>
    </form>
  )
}

function ConfirmSetupForm({
  setup,
  onCancel,
  onEnabled,
}: {
  setup: TwoFactorSetup
  onCancel: () => void
  onEnabled: (codes: string[]) => void
}) {
  const enable = useEnableTwoFactor()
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
    try {
      onEnabled((await enable.mutateAsync(code)).recovery_codes)
    } catch (error) {
      const message = applyServerErrors(error, setError, ['code'])
      if (message) toast.error(message)
    }
  })

  return (
    <div className="grid gap-4">
      <ol className="grid list-decimal gap-1 pl-5 text-sm">
        <li>Abre tu app de autenticación y añade una cuenta nueva.</li>
        <li>Escanea el código QR o escribe la clave a mano.</li>
        <li>Escribe el código de 6 dígitos que te muestra la app.</li>
      </ol>
      <div className="flex flex-wrap items-start gap-6">
        <QrCode value={setup.otpauth_uri} label="Código QR para la app de autenticación" />
        <div className="grid gap-1 text-sm">
          <span className="text-muted-foreground">Clave para escribir a mano:</span>
          <code className="rounded bg-muted px-2 py-1 font-mono break-all" aria-label="Clave secreta">
            {setup.secret.match(/.{1,4}/g)?.join(' ')}
          </code>
        </div>
      </div>
      <form
        onSubmit={onSubmit}
        noValidate
        aria-label="Confirmar la verificación en dos pasos"
        className="grid max-w-sm gap-4"
      >
        <FormField label="Código de la app" error={errors.code?.message}>
          <Input autoComplete="one-time-code" inputMode="numeric" {...register('code')} />
        </FormField>
        <div className="flex flex-wrap gap-2">
          <Button type="submit" disabled={isSubmitting}>
            {isSubmitting ? 'Comprobando…' : 'Confirmar y activar'}
          </Button>
          <Button type="button" variant="outline" onClick={onCancel}>
            Cancelar
          </Button>
        </div>
      </form>
    </div>
  )
}

type Action = 'regenerate' | 'disable'

function EnabledPanel({
  remaining,
  onNewCodes,
}: {
  remaining: number
  onNewCodes: (codes: string[]) => void
}) {
  const [action, setAction] = useState<Action | null>(null)

  return (
    <div className="grid gap-4">
      <p className="text-sm">
        Te quedan <strong>{remaining}</strong> {remaining === 1 ? 'código' : 'códigos'} de recuperación.
        {remaining <= 3 && ' Genera unos nuevos para no quedarte sin ellos.'}
      </p>
      {action ? (
        <PasswordAndCodeForm
          action={action}
          onCancel={() => setAction(null)}
          onNewCodes={(codes) => {
            setAction(null)
            onNewCodes(codes)
          }}
        />
      ) : (
        <div className="flex flex-wrap gap-2">
          <Button type="button" variant="outline" onClick={() => setAction('regenerate')}>
            Generar códigos nuevos
          </Button>
          <Button type="button" variant="destructive" onClick={() => setAction('disable')}>
            Desactivar
          </Button>
        </div>
      )}
    </div>
  )
}

function PasswordAndCodeForm({
  action,
  onCancel,
  onNewCodes,
}: {
  action: Action
  onCancel: () => void
  onNewCodes: (codes: string[]) => void
}) {
  const disable = useDisableTwoFactor()
  const regenerate = useRegenerateRecoveryCodes()
  const {
    register,
    handleSubmit,
    setError,
    formState: { errors, isSubmitting },
  } = useForm<PasswordAndCodeValues>({
    resolver: zodResolver(passwordAndCodeSchema),
    defaultValues: { password: '', code: '' },
  })

  const onSubmit = handleSubmit(async (values) => {
    try {
      if (action === 'disable') {
        await disable.mutateAsync(values)
        toast.success('Verificación en dos pasos desactivada')
        onCancel()
      } else {
        onNewCodes((await regenerate.mutateAsync(values)).recovery_codes)
      }
    } catch (error) {
      const message = applyServerErrors(error, setError, ['password', 'code'])
      if (message) toast.error(message)
    }
  })

  const label =
    action === 'disable'
      ? 'Desactivar la verificación en dos pasos'
      : 'Generar códigos de recuperación nuevos'
  return (
    <form onSubmit={onSubmit} noValidate aria-label={label} className="grid max-w-sm gap-4">
      <p className="text-sm text-muted-foreground">
        {action === 'disable'
          ? 'Para desactivarla, confirma tu contraseña y un código de la app (o uno de recuperación).'
          : 'Los códigos anteriores dejarán de servir. Confirma tu contraseña y un código de la app.'}
      </p>
      <FormField label="Contraseña" error={errors.password?.message}>
        <Input type="password" autoComplete="current-password" {...register('password')} />
      </FormField>
      <FormField label="Código" error={errors.code?.message}>
        <Input autoComplete="one-time-code" {...register('code')} />
      </FormField>
      <div className="flex flex-wrap gap-2">
        <Button
          type="submit"
          variant={action === 'disable' ? 'destructive' : 'default'}
          disabled={isSubmitting}
        >
          {action === 'disable' ? 'Desactivar' : 'Generar códigos'}
        </Button>
        <Button type="button" variant="outline" onClick={onCancel}>
          Cancelar
        </Button>
      </div>
    </form>
  )
}
