import { MailWarning } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { ApiError } from '@/shared/api/client'
import { useMe, useResendVerification } from '../api'

/** Aviso del panel mientras el email de la cuenta no está verificado. */
export function VerifyEmailBanner() {
  const { data: me } = useMe()
  const resend = useResendVerification()
  if (!me || me.user.email_verified) return null

  const onResend = () =>
    resend.mutate(undefined, {
      onSuccess: () => toast.success(`Te hemos enviado un enlace nuevo a ${me.user.email}`),
      onError: (error) =>
        toast.error(
          error instanceof ApiError && error.status === 429
            ? 'Has pedido demasiados enlaces. Espera unos minutos.'
            : 'No se pudo enviar el enlace. Inténtalo de nuevo.',
        ),
    })

  return (
    <div role="status" className="border-b border-warning/40 bg-warning/15">
      <div className="mx-auto flex max-w-6xl flex-wrap items-center gap-x-4 gap-y-2 px-4 py-2.5 text-sm">
        <MailWarning aria-hidden="true" className="size-4 shrink-0" />
        <p className="min-w-0 flex-1">
          <span className="font-medium">Confirma tu email.</span> Te enviamos un enlace a {me.user.email}.
          Hasta entonces tu página de reservas no está publicada y no puedes invitar a tu equipo.
        </p>
        <Button
          size="sm"
          variant="outline"
          onClick={onResend}
          disabled={resend.isPending || resend.isSuccess}
        >
          {resend.isSuccess ? 'Enlace enviado' : resend.isPending ? 'Enviando…' : 'Reenviar enlace'}
        </Button>
      </div>
    </div>
  )
}
