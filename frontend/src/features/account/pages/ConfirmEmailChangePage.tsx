import { useEffect, useRef } from 'react'
import { Link, useSearchParams } from 'react-router'
import { useMe } from '@/features/auth/api'
import { AuthLayout } from '@/features/auth/components/AuthLayout'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { ApiError } from '@/shared/api/client'
import { usePageTitle } from '@/shared/lib/use-page-title'
import { useConfirmEmailChange } from '../api'

/** Abre el enlace enviado al email nuevo. Funciona con o sin sesión. */
export function ConfirmEmailChangePage() {
  usePageTitle('Confirmar email nuevo')
  const [params] = useSearchParams()
  const token = params.get('token') ?? ''
  const confirm = useConfirmEmailChange()
  const { mutate } = confirm
  const { data: me } = useMe()
  // Un solo uso: se envía una vez aunque el efecto se repita (StrictMode).
  const sent = useRef(false)

  useEffect(() => {
    if (!token || sent.current) return
    sent.current = true
    mutate(token)
  }, [token, mutate])

  const next = me ? (
    <Link to="/app/account" className="font-medium text-primary hover:underline">
      Ir a mi cuenta
    </Link>
  ) : (
    <Link to="/login" className="font-medium text-primary hover:underline">
      Iniciar sesión
    </Link>
  )

  if (!token) {
    return (
      <AuthLayout title="Enlace no válido" footer={next}>
        <FormAlert message="El enlace está incompleto. Ábrelo de nuevo desde el correo." />
      </AuthLayout>
    )
  }
  if (confirm.isSuccess) {
    return (
      <AuthLayout title="Email cambiado" footer={next}>
        <FormAlert
          tone="success"
          message="Listo: a partir de ahora entra con tu email nuevo. Hemos cerrado tus sesiones en otros dispositivos."
        />
      </AuthLayout>
    )
  }
  if (confirm.isError) {
    const taken = confirm.error instanceof ApiError && confirm.error.status === 409
    return (
      <AuthLayout title="No se pudo cambiar el email" footer={next}>
        <FormAlert
          message={
            taken
              ? 'Ese email ya lo usa otra cuenta. Pide el cambio a otra dirección desde «Mi cuenta».'
              : 'El enlace no es válido, ya se usó o ha caducado. Pide el cambio de nuevo desde «Mi cuenta».'
          }
        />
      </AuthLayout>
    )
  }
  return (
    <AuthLayout title="Confirmando tu email nuevo…" footer={next}>
      <p className="text-sm text-muted-foreground" role="status">
        Un momento.
      </p>
    </AuthLayout>
  )
}
