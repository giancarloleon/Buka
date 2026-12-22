import { useAvailability } from '@/features/availability/api'
import { formatTime } from '@/shared/lib/datetime'
import { formatMoney } from '@/shared/lib/money'
import { SlotChips } from '@/components/slot-chips'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { useVocabulary } from '@/features/auth/api'

type Props = {
  serviceId: string | undefined
  date: string
  employeeId?: string | undefined
  /** Hora local elegida, "HH:MM". */
  value: string
  onChange: (time: string) => void
  idPrefix: string
  /** Muestra el precio de cada hora si cambia según la franja (no al reprogramar: el precio se conserva). */
  priceCurrency?: string
}

/**
 * Horas libres como botones + hora manual. La hora manual permite al personal
 * atender sin cita o fuera de la rejilla; el backend valida igualmente el
 * horario, los bloqueos y las demás reservas.
 */
export function SlotPicker({ serviceId, date, employeeId, value, onChange, idPrefix, priceCurrency }: Props) {
  const { data, isFetching } = useAvailability({
    date,
    ...(serviceId ? { serviceId } : {}),
    ...(employeeId ? { employeeId } : {}),
  })
  const slots = data?.slots.map((s) => formatTime(s.starts_at, data.timezone)) ?? []
  const v = useVocabulary()
  // Solo si hay precios distintos entre horas (tarifas por franja).
  const distinct = new Set(data?.slots.map((s) => s.price_cents))
  const prices =
    priceCurrency && data && distinct.size > 1
      ? Object.fromEntries(
          data.slots.map((s) => [
            formatTime(s.starts_at, data.timezone),
            formatMoney(s.price_cents ?? 0, priceCurrency),
          ]),
        )
      : undefined

  return (
    <div className="grid gap-2">
      <span className="text-sm font-medium">Hora</span>
      {!serviceId ? (
        <p className="text-sm text-muted-foreground">{v.chooseService} para ver las horas libres.</p>
      ) : isFetching && !data ? (
        <p className="text-sm text-muted-foreground">Buscando horas libres…</p>
      ) : slots.length === 0 ? (
        <p className="text-sm text-muted-foreground">No hay horas libres ese día para clientes.</p>
      ) : (
        <SlotChips times={slots} value={value} onChange={onChange} label="Horas libres" prices={prices} />
      )}
      <div className="flex items-center gap-2">
        <Label htmlFor={`${idPrefix}-manual-time`} className="text-xs font-normal text-muted-foreground">
          u otra hora
        </Label>
        <Input
          id={`${idPrefix}-manual-time`}
          type="time"
          className="w-32"
          value={value}
          onChange={(e) => onChange(e.target.value)}
        />
      </div>
    </div>
  )
}
