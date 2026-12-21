import { useState } from 'react'
import { FormField } from '@/components/form-field'
import { NativeSelect } from '@/components/native-select'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import type { Service } from '@/features/services/api'
import { formatTime, todayIn } from '@/shared/lib/datetime'
import { useAvailability } from './api'

type Props = {
  services: Service[]
  timezone: string
  employeeId?: string
}

/**
 * Vista previa de las horas que verán los clientes. Sirve para comprobar que
 * horario, descansos y bloqueos están bien configurados.
 */
export function AvailabilityPreviewCard({ services, timezone, employeeId }: Props) {
  const bookable = services.filter((s) => s.is_active)
  const [serviceId, setServiceId] = useState<string | undefined>(bookable[0]?.id)
  const [date, setDate] = useState(() => todayIn(timezone))
  const selected = serviceId ?? bookable[0]?.id
  const { data, isFetching, isError } = useAvailability({
    date,
    ...(selected ? { serviceId: selected } : {}),
    ...(employeeId ? { employeeId } : {}),
  })

  return (
    <Card>
      <CardHeader>
        <CardTitle>Horas disponibles</CardTitle>
        <CardDescription>
          Lo que verán tus clientes al reservar, según el horario y los bloqueos.
        </CardDescription>
      </CardHeader>
      <CardContent className="grid gap-4">
        {bookable.length === 0 ? (
          <p className="text-sm text-muted-foreground">
            Asigna algún servicio activo para ver su disponibilidad.
          </p>
        ) : (
          <>
            <div className="grid gap-4 sm:grid-cols-2">
              <FormField label="Servicio">
                <NativeSelect value={selected} onChange={(e) => setServiceId(e.target.value)}>
                  {bookable.map((s) => (
                    <option key={s.id} value={s.id}>
                      {s.name} ({s.duration_minutes} min)
                    </option>
                  ))}
                </NativeSelect>
              </FormField>
              <FormField label="Día">
                <Input
                  type="date"
                  value={date}
                  min={todayIn(timezone)}
                  onChange={(e) => setDate(e.target.value)}
                />
              </FormField>
            </div>
            <div aria-live="polite" aria-busy={isFetching}>
              {isError ? (
                <p className="text-sm text-destructive">No se pudo calcular la disponibilidad.</p>
              ) : isFetching && !data ? (
                <p className="text-sm text-muted-foreground">Calculando…</p>
              ) : data && data.slots.length === 0 ? (
                <p className="text-sm text-muted-foreground">No hay horas disponibles ese día.</p>
              ) : (
                <ul className="flex flex-wrap gap-2" aria-label="Horas disponibles">
                  {data?.slots.map((slot) => (
                    <li
                      key={slot.starts_at}
                      className="rounded-md border bg-accent px-2.5 py-1 text-sm font-medium tabular-nums text-accent-foreground"
                    >
                      {formatTime(slot.starts_at, data.timezone)}
                    </li>
                  ))}
                </ul>
              )}
            </div>
          </>
        )}
      </CardContent>
    </Card>
  )
}
