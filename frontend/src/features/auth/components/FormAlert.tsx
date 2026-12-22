import { CircleAlert, CircleCheck } from 'lucide-react'
import type { ReactNode } from 'react'
import { Alert, AlertDescription } from '@/components/ui/alert'

export function FormAlert({
  message,
  tone = 'error',
  children,
}: {
  message: string | null
  tone?: 'error' | 'success'
  /** Contenido extra bajo el mensaje (p. ej. un enlace para resolverlo). */
  children?: ReactNode
}) {
  if (!message) return null
  const Icon = tone === 'error' ? CircleAlert : CircleCheck
  return (
    <Alert variant={tone === 'error' ? 'destructive' : 'default'}>
      <Icon aria-hidden="true" />
      <AlertDescription>
        {message}
        {children}
      </AlertDescription>
    </Alert>
  )
}
