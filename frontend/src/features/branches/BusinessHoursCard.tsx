import { Plus, X } from 'lucide-react'
import { useState } from 'react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { Switch } from '@/components/ui/switch'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { ApiError } from '@/shared/api/client'
import { type HoursInterval, useBusinessHours, useSaveBusinessHours } from './api'
import {
  MAX_INTERVALS_PER_DAY,
  WEEKDAYS,
  type Week,
  slotKey,
  toPayload,
  validateWeek,
  weekFromIntervals,
} from './hours'

export function BusinessHoursCard({ branchId, canEdit }: { branchId: string; canEdit: boolean }) {
  const { data, isPending, dataUpdatedAt } = useBusinessHours(branchId)

  return (
    <Card>
      <CardHeader>
        <CardTitle>Horario de atención</CardTitle>
        <CardDescription>
          Puedes partir el día en varios tramos (p. ej. mañana y tarde). Los días sin tramos están cerrados.
        </CardDescription>
      </CardHeader>
      <CardContent className="grid gap-4">
        {isPending || !data ? (
          <p className="text-sm text-muted-foreground">Cargando horario…</p>
        ) : (
          // Al guardar llega el horario nuevo del servidor: el editor se reinicia con él.
          <HoursEditor key={dataUpdatedAt} branchId={branchId} canEdit={canEdit} initial={data.intervals} />
        )}
      </CardContent>
    </Card>
  )
}

function HoursEditor({
  branchId,
  canEdit,
  initial,
}: {
  branchId: string
  canEdit: boolean
  initial: HoursInterval[]
}) {
  const save = useSaveBusinessHours(branchId)
  const [week, setWeek] = useState<Week>(() => weekFromIntervals(initial))
  const [errors, setErrors] = useState<Record<string, string>>({})
  const [formError, setFormError] = useState<string | null>(null)
  const [dirty, setDirty] = useState(false)

  const update = (weekday: number, fn: (slots: Week[number]) => Week[number]) => {
    setWeek((w) => ({ ...w, [weekday]: fn(w[weekday] ?? []) }))
    setDirty(true)
    setErrors({})
  }

  const onSave = async () => {
    setFormError(null)
    const clientErrors = validateWeek(week)
    setErrors(clientErrors)
    if (Object.keys(clientErrors).length > 0) return

    const { intervals, keys } = toPayload(week)
    try {
      await save.mutateAsync(intervals)
      toast.success('Horario guardado')
    } catch (error) {
      if (error instanceof ApiError && error.fields.length > 0) {
        // "intervals[3]" → tramo correspondiente en la semana.
        const mapped: Record<string, string> = {}
        for (const { field, message } of error.fields) {
          const index = Number(/^intervals\[(\d+)\]$/.exec(field)?.[1])
          const key = keys[index]
          if (key) mapped[key] = message
          else setFormError(message)
        }
        setErrors(mapped)
      } else {
        setFormError(error instanceof ApiError ? error.message : 'No se pudo guardar el horario')
      }
    }
  }

  return (
    <>
      <FormAlert message={formError} />
      <ul className="grid divide-y">
        {WEEKDAYS.map(({ value: weekday, label }) => {
          const slots = week[weekday] ?? []
          const open = slots.length > 0
          return (
            <li key={weekday} className="grid gap-2 py-3 sm:grid-cols-[9rem_1fr] sm:items-start">
              <div className="flex items-center gap-3 sm:pt-1.5">
                <Switch
                  id={`day-${weekday}`}
                  checked={open}
                  disabled={!canEdit}
                  aria-label={`${label}: ${open ? 'abierto' : 'cerrado'}`}
                  onCheckedChange={(on) =>
                    update(weekday, () => (on ? [{ opens_at: '09:00', closes_at: '19:00' }] : []))
                  }
                />
                <label htmlFor={`day-${weekday}`} className="text-sm font-medium">
                  {label}
                </label>
              </div>
              {!open ? (
                <p className="text-sm text-muted-foreground sm:pt-1.5">Cerrado</p>
              ) : (
                <div className="grid gap-2">
                  {slots.map((slot, i) => {
                    const error = errors[slotKey(weekday, i)]
                    const errorId = `hours-${weekday}-${i}-error`
                    return (
                      <div key={i} className="grid gap-1">
                        <div className="flex flex-wrap items-center gap-2">
                          <Input
                            type="time"
                            className="w-32"
                            aria-label={`${label}, tramo ${i + 1}: apertura`}
                            aria-invalid={error ? true : undefined}
                            aria-describedby={error ? errorId : undefined}
                            value={slot.opens_at}
                            disabled={!canEdit}
                            onChange={(e) =>
                              update(weekday, (s) =>
                                s.map((x, j) => (j === i ? { ...x, opens_at: e.target.value } : x)),
                              )
                            }
                          />
                          <span aria-hidden="true" className="text-muted-foreground">
                            –
                          </span>
                          <Input
                            type="time"
                            className="w-32"
                            aria-label={`${label}, tramo ${i + 1}: cierre`}
                            aria-invalid={error ? true : undefined}
                            aria-describedby={error ? errorId : undefined}
                            value={slot.closes_at}
                            disabled={!canEdit}
                            onChange={(e) =>
                              update(weekday, (s) =>
                                s.map((x, j) => (j === i ? { ...x, closes_at: e.target.value } : x)),
                              )
                            }
                          />
                          {canEdit && slots.length > 1 && (
                            <Button
                              variant="ghost"
                              size="icon-sm"
                              aria-label={`Quitar tramo ${i + 1} del ${label.toLowerCase()}`}
                              onClick={() => update(weekday, (s) => s.filter((_, j) => j !== i))}
                            >
                              <X aria-hidden="true" />
                            </Button>
                          )}
                        </div>
                        {error && (
                          <p id={errorId} className="text-xs font-medium text-destructive">
                            {error}
                          </p>
                        )}
                      </div>
                    )
                  })}
                  {canEdit && slots.length < MAX_INTERVALS_PER_DAY && (
                    <Button
                      variant="link"
                      size="sm"
                      className="h-auto justify-self-start p-0"
                      onClick={() =>
                        update(weekday, (s) => [
                          ...s,
                          { opens_at: s.at(-1)?.closes_at ?? '15:00', closes_at: '' },
                        ])
                      }
                    >
                      <Plus aria-hidden="true" />
                      Añadir tramo
                    </Button>
                  )}
                </div>
              )}
            </li>
          )
        })}
      </ul>
      {canEdit && (
        <div className="flex justify-end">
          <Button onClick={onSave} disabled={!dirty || save.isPending}>
            {save.isPending ? 'Guardando…' : 'Guardar horario'}
          </Button>
        </div>
      )}
    </>
  )
}
