import { zodResolver } from '@hookform/resolvers/zod'
import { CircleCheck, MailWarning } from 'lucide-react'
import { useState } from 'react'
import { useForm } from 'react-hook-form'
import { toast } from 'sonner'
import { FormField } from '@/components/form-field'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import type { Me } from '@/features/auth/api'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { type ChangeEmailValues, changeEmailSchema } from '@/features/auth/schemas'
import { applyServerErrors } from '@/shared/forms/server-errors'
import { useRequestEmailChange } from './api'

/** Email de la cuenta: estado de verificación y cambio (se confirma desde el buzón nuevo). */
export function EmailCard({ user }: { user: Me['user'] }) {
  const [editing, setEditing] = useState(false)

  return (
    <Card>
      <CardHeader>
        <CardTitle>Email</CardTitle>
        <CardDescription>Con él inicias sesión y recibes los avisos de ReservaPro.</CardDescription>
      </CardHeader>
      <CardContent className="grid gap-4">
        <div className="flex flex-wrap items-center gap-2 text-sm">
          <span>{user.email}</span>
          {user.email_verified ? (
            <span className="inline-flex items-center gap-1">
              <CircleCheck aria-hidden="true" className="size-4 text-success" /> Confirmado
            </span>
          ) : (
            <span className="inline-flex items-center gap-1">
              <MailWarning aria-hidden="true" className="size-4" /> Pendiente de confirmar
            </span>
          )}
        </div>
        {user.pending_email && (
          <FormAlert
            tone="success"
            message={`Cambio pendiente: abre el enlace que enviamos a ${user.pending_email} para usarlo en tu cuenta.`}
          />
        )}
        {editing ? (
          <ChangeEmailForm onDone={() => setEditing(false)} />
        ) : (
          <div>
            <Button type="button" variant="outline" onClick={() => setEditing(true)}>
              Cambiar email
            </Button>
          </div>
        )}
      </CardContent>
    </Card>
  )
}

function ChangeEmailForm({ onDone }: { onDone: () => void }) {
  const change = useRequestEmailChange()
  const {
    register,
    handleSubmit,
    setError,
    formState: { errors, isSubmitting },
  } = useForm<ChangeEmailValues>({
    resolver: zodResolver(changeEmailSchema),
    defaultValues: { new_email: '', password: '' },
  })

  const onSubmit = handleSubmit(async (values) => {
    try {
      await change.mutateAsync(values)
      toast.success('Te hemos enviado un enlace al email nuevo para confirmarlo')
      onDone()
    } catch (error) {
      const message = applyServerErrors(error, setError, ['new_email', 'password'])
      if (message) toast.error(message)
    }
  })

  return (
    <form onSubmit={onSubmit} noValidate aria-label="Cambiar email" className="grid max-w-sm gap-4">
      <FormField
        label="Email nuevo"
        error={errors.new_email?.message}
        hint="Te enviaremos un enlace; el email no cambia hasta que lo abras."
      >
        <Input type="email" autoComplete="email" {...register('new_email')} />
      </FormField>
      <FormField label="Contraseña" error={errors.password?.message}>
        <Input type="password" autoComplete="current-password" {...register('password')} />
      </FormField>
      <div className="flex flex-wrap gap-2">
        <Button type="submit" disabled={isSubmitting}>
          {isSubmitting ? 'Enviando…' : 'Enviar enlace'}
        </Button>
        <Button type="button" variant="outline" onClick={onDone}>
          Cancelar
        </Button>
      </div>
    </form>
  )
}
