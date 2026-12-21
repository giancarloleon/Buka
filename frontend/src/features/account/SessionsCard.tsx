import { Monitor } from 'lucide-react'
import { toast } from 'sonner'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Skeleton } from '@/components/ui/skeleton'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { formatDateTime } from '@/shared/lib/datetime'
import { detectTimezone } from '@/shared/lib/locale'
import { useRevokeOtherSessions, useRevokeSession, useSessions } from './api'

export function SessionsCard() {
  const { data: sessions, isPending, isError } = useSessions()
  const revoke = useRevokeSession()
  const revokeOthers = useRevokeOtherSessions()
  const tz = detectTimezone()
  const others = sessions?.filter((s) => !s.current).length ?? 0

  const onRevokeOthers = () =>
    revokeOthers.mutate(undefined, {
      onSuccess: () => toast.success('Hemos cerrado tus otras sesiones'),
      onError: () => toast.error('No se pudieron cerrar las sesiones. Inténtalo de nuevo.'),
    })

  return (
    <Card>
      <CardHeader>
        <CardTitle>Sesiones abiertas</CardTitle>
        <CardDescription>
          Dispositivos con tu cuenta abierta. Si no reconoces alguno, ciérralo y cambia tu contraseña.
        </CardDescription>
      </CardHeader>
      <CardContent className="grid gap-4">
        {isPending && <Skeleton className="h-16 w-full" />}
        <FormAlert message={isError ? 'No se pudieron cargar las sesiones.' : null} />
        {sessions && (
          <ul className="divide-y rounded-md border" aria-label="Sesiones abiertas">
            {sessions.map((s) => (
              <li key={s.id} className="flex flex-wrap items-center gap-3 px-4 py-3">
                <Monitor aria-hidden="true" className="size-4 shrink-0 text-muted-foreground" />
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-2 text-sm font-medium">
                    {s.device}
                    {s.current && <Badge variant="secondary">Esta sesión</Badge>}
                  </div>
                  <div className="text-xs text-muted-foreground">
                    Iniciada el {formatDateTime(s.created_at, tz)} · última actividad{' '}
                    {formatDateTime(s.last_seen_at, tz)}
                  </div>
                </div>
                {!s.current && (
                  <Button
                    size="sm"
                    variant="outline"
                    aria-label={`Cerrar la sesión de ${s.device}`}
                    disabled={revoke.isPending}
                    onClick={() =>
                      revoke.mutate(s.id, {
                        onSuccess: () => toast.success('Sesión cerrada'),
                        onError: () => toast.error('No se pudo cerrar la sesión.'),
                      })
                    }
                  >
                    Cerrar
                  </Button>
                )}
              </li>
            ))}
          </ul>
        )}
        {others > 0 && (
          <div>
            <Button variant="outline" onClick={onRevokeOthers} disabled={revokeOthers.isPending}>
              Cerrar todas las demás
            </Button>
          </div>
        )}
      </CardContent>
    </Card>
  )
}
