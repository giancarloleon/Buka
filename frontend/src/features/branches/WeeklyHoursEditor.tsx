import { Plus, X } from 'lucide-react'
import { useState } from 'react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Switch } from '@/components/ui/switch'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { ApiError } from '@/shared/api/client'
import type { HoursInterval } from './api'
import {
  MAX_INTERVALS_PER_DAY,
  WEEKDAYS,
  type Week,
  slotKey,
  toPayload,
  validateWeek,
  weekFromIntervals,
} from './hours'

type WeeklyHoursEditorProps = {
  initial: HoursInterval[]
  canEdit: boolean
  /** Guarda la semana; si lanza un `ApiError` con campos `intervals[i]`, se muestran en cada tramo. */
  onSave: (intervals: HoursInterval[]) => Promise<unknown>
  /** Texto para un día sin tramos ("Cerrado", "Libra"…). */
  closedLabel?: string
  /** Prefijo de ids para poder tener varios editores en la misma página. */
  idPrefix: string
}

/**
 * Editor de un horario semanal con varios tramos por día. Lo usan el horario del
 * local y el de cada empleado. Se monta con el horario inicial; para reiniciarlo
 * tras guardar, el padre cambia su `key`.
 */
export function WeeklyHoursEditor({
  initial,
  canEdit,
  onSave: save,
  closedLabel = 'Cerrado',
  idPrefix,
}: WeeklyHoursEditorProps) {
  const [saving, setSaving] = useState(false)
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
    setSaving(true)
    try {
      await save(intervals)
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
    } finally {
      setSaving(false)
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
                  id={`${idPrefix}-day-${weekday}`}
                  checked={open}
                  disabled={!canEdit}
                  aria-label={`${label}: ${open ? 'abierto' : closedLabel.toLowerCase()}`}
                  onCheckedChange={(on) =>
                    update(weekday, () => (on ? [{ opens_at: '09:00', closes_at: '19:00' }] : []))
                  }
                />
                <label htmlFor={`${idPrefix}-day-${weekday}`} className="text-sm font-medium">
                  {label}
                </label>
              </div>
              {!open ? (
                <p className="text-sm text-muted-foreground sm:pt-1.5">{closedLabel}</p>
              ) : (
                <div className="grid gap-2">
                  {slots.map((slot, i) => {
                    const error = errors[slotKey(weekday, i)]
                    const errorId = `${idPrefix}-${weekday}-${i}-error`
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
          <Button onClick={onSave} disabled={!dirty || saving}>
            {saving ? 'Guardando…' : 'Guardar horario'}
          </Button>
        </div>
      )}
    </>
  )
}
