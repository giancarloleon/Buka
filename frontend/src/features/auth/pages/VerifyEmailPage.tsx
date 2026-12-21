import { useEffect, useRef } from 'react'
import { Link, useSearchParams } from 'react-router'
import { usePageTitle } from '@/shared/lib/use-page-title'
import { useMe, useVerifyEmail } from '../api'
import { AuthLayout } from '../components/AuthLayout'
import { FormAlert } from '../components/FormAlert'

/** Abre el enlace del correo de verificación. Funciona con o sin sesión. */
export function VerifyEmailPage() {
  usePageTitle('Confirmar email')
  const [params] = useSearchParams()
  const token = params.get('token') ?? ''
  const verify = useVerifyEmail()
  const { mutate } = verify
  const { data: me } = useMe()
  // El enlace es de un solo uso: se envía una vez aunque el efecto se repita (StrictMode).
  const sent = useRef(false)

  useEffect(() => {
    if (!token || sent.current) return
    sent.current = true
    mutate(token)
  }, [token, mutate])

  const next = me ? (
    <Link to="/app" className="font-medium text-primary hover:underline">
      Ir al panel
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
  if (verify.isSuccess) {
    return (
      <AuthLayout title="Email confirmado" footer={next}>
        <FormAlert
          tone="success"
          message="Gracias. Tu página de reservas ya está publicada y puedes invitar a tu equipo."
        />
      </AuthLayout>
    )
  }
  if (verify.isError) {
    return (
      <AuthLayout title="No se pudo confirmar" footer={next}>
        <FormAlert message="El enlace no es válido, ya se usó o ha caducado. Pide uno nuevo desde el aviso del panel." />
      </AuthLayout>
    )
  }
  return (
    <AuthLayout title="Confirmando tu email…" footer={next}>
      <p className="text-sm text-muted-foreground" role="status">
        Un momento.
      </p>
    </AuthLayout>
  )
}
