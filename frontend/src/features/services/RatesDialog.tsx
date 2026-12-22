import { Plus, Trash2 } from 'lucide-react'
import { useState } from 'react'
import { toast } from 'sonner'
import { cn } from 'cn'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { ApiError } from '@/shared/api/client'
import { formatMoney, inputToMinor, minorToInput } from '@/shared/lib/money'
import { type Service, useSaveServiceRates, useServiceRates } from './api'
import { type RateRow, WEEKDAY_NAMES, WEEKDAY_SHORT, expandRows, groupRates } from './rates'

type Props = { service: Service | null; currency: string; onOpenChange: (open: boolean) => void }

/** Precios por día y hora de inicio (p. ej. noches y fines de semana más caros). */
export function RatesDialog({ service, currency, onOpenChange }: Props) {
  return (
    <Dialog open={service !== null} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[90svh] overflow-y-auto sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>Tarifas de {service?.name}</DialogTitle>
          <DialogDescription>
            El precio depende de la hora de inicio de la reserva. Fuera de estas franjas se cobra el precio
            base
            {service ? ` (${formatMoney(service.price_cents, currency)})` : ''}. Las reservas ya hechas
            conservan su precio.
          </DialogDescription>
        </DialogHeader>
        {service && <RatesForm service={service} currency={currency} onDone={() => onOpenChange(false)} />}
      </DialogContent>
    </Dialog>
  )
}

type EditRow = Omit<RateRow, 'price_cents'> & { key: number; price: string }

function RatesForm({
  service,
  currency,
  onDone,
}: {
  service: Service
  currency: string
  onDone: () => void
}) {
  const { data, isPending } = useServiceRates(service.id)
  if (isPending) return <p className="text-sm text-muted-foreground">Cargando tarifas…</p>
  const rows: EditRow[] = groupRates(data?.rates ?? []).map((r, i) => ({
    key: i,
    days: r.days,
    starts_at: r.starts_at,
    ends_at: r.ends_at,
    price: minorToInput(r.price_cents, currency),
  }))
  return <RatesEditor service={service} currency={currency} initial={rows} onDone={onDone} />
}

function RatesEditor({
  service,
  currency,
  initial,
  onDone,
}: {
  service: Service
  currency: string
  initial: EditRow[]
  onDone: () => void
}) {
  const save = useSaveServiceRates(service.id)
  const [rows, setRows] = useState<EditRow[]>(initial)
  const [nextKey, setNextKey] = useState(initial.length)
  const [error, setError] = useState<string | null>(null)

  const update = (key: number, change: Partial<EditRow>) =>
    setRows((rs) => rs.map((r) => (r.key === key ? { ...r, ...change } : r)))
  const add = () => {
    setRows((rs) => [
      ...rs,
      {
        key: nextKey,
        days: [1, 2, 3, 4, 5],
        starts_at: '18:00',
        ends_at: '23:00',
        price: minorToInput(service.price_cents, currency),
      },
    ])
    setNextKey((k) => k + 1)
  }

  const onSave = async () => {
    setError(null)
    const parsed: RateRow[] = []
    for (const [i, r] of rows.entries()) {
      const price = inputToMinor(r.price, currency)
      if (r.days.length === 0) return setError(`Franja ${i + 1}: elige al menos un día.`)
      if (!r.starts_at || !r.ends_at || r.starts_at >= r.ends_at)
        return setError(`Franja ${i + 1}: la hora de inicio debe ser anterior a la de fin.`)
      if (price === null) return setError(`Franja ${i + 1}: el precio no es válido.`)
      parsed.push({ days: r.days, starts_at: r.starts_at, ends_at: r.ends_at, price_cents: price })
    }
    try {
      await save.mutateAsync(expandRows(parsed))
      toast.success('Tarifas guardadas')
      onDone()
    } catch (err) {
      setError(
        err instanceof ApiError && err.code === 'validation_error'
          ? 'Hay franjas que se solapan en algún día. Revisa las horas.'
          : err instanceof ApiError
            ? err.message
            : 'No se pudieron guardar las tarifas.',
      )
    }
  }

  return (
    <div className="grid gap-4">
      <FormAlert message={error} />
      {rows.length === 0 && (
        <p className="text-sm text-muted-foreground">Sin franjas: siempre se cobra el precio base.</p>
      )}
      <ul className="grid gap-3">
        {rows.map((row, i) => (
          <li key={row.key} className="grid gap-3 rounded-lg border p-3">
            <div className="flex items-center justify-between gap-2">
              <span className="text-sm font-medium">Franja {i + 1}</span>
              <Button
                variant="ghost"
                size="icon-sm"
                aria-label={`Quitar franja ${i + 1}`}
                onClick={() => setRows((rs) => rs.filter((r) => r.key !== row.key))}
              >
                <Trash2 aria-hidden="true" />
              </Button>
            </div>
            <div role="group" aria-label={`Días de la franja ${i + 1}`} className="flex flex-wrap gap-1.5">
              {WEEKDAY_SHORT.map((label, idx) => {
                const day = idx + 1
                const on = row.days.includes(day)
                return (
                  <button
                    key={day}
                    type="button"
                    aria-pressed={on}
                    aria-label={WEEKDAY_NAMES[idx]}
                    onClick={() =>
                      update(row.key, { days: on ? row.days.filter((d) => d !== day) : [...row.days, day] })
                    }
                    className={cn(
                      'size-9 rounded-md border text-sm font-medium transition-colors',
                      'focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:outline-none',
                      on
                        ? 'border-primary bg-primary text-primary-foreground'
                        : 'bg-background hover:bg-accent',
                    )}
                  >
                    {label}
                  </button>
                )
              })}
            </div>
            <div className="grid grid-cols-3 gap-2">
              <div className="grid gap-1">
                <Label htmlFor={`from-${row.key}`}>Desde</Label>
                <Input
                  id={`from-${row.key}`}
                  type="time"
                  value={row.starts_at}
                  onChange={(e) => update(row.key, { starts_at: e.target.value })}
                />
              </div>
              <div className="grid gap-1">
                <Label htmlFor={`to-${row.key}`}>Hasta</Label>
                <Input
                  id={`to-${row.key}`}
                  type="time"
                  value={row.ends_at}
                  onChange={(e) => update(row.key, { ends_at: e.target.value })}
                />
              </div>
              <div className="grid gap-1">
                <Label htmlFor={`price-${row.key}`}>Precio</Label>
                <Input
                  id={`price-${row.key}`}
                  inputMode="decimal"
                  value={row.price}
                  onChange={(e) => update(row.key, { price: e.target.value })}
                />
              </div>
            </div>
          </li>
        ))}
      </ul>
      <Button variant="outline" className="justify-self-start" onClick={add}>
        <Plus aria-hidden="true" />
        Añadir franja
      </Button>
      <DialogFooter>
        <Button onClick={onSave} disabled={save.isPending}>
          {save.isPending ? 'Guardando…' : 'Guardar tarifas'}
        </Button>
      </DialogFooter>
    </div>
  )
}
