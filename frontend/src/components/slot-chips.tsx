import { cn } from 'cn'

type Props = {
  /** Horas locales "HH:MM". */
  times: string[]
  value: string
  onChange: (time: string) => void
  label: string
  size?: 'sm' | 'lg'
  /** Precio ya formateado por hora, si cambia según la franja. */
  prices?: Record<string, string>
  /** Varias horas a la vez (casillas): las elegidas y el máximo. */
  multiple?: { values: string[]; max: number; onChange: (times: string[]) => void }
}

/** Horas disponibles como grupo de opciones accesible (radiogroup). */
export function SlotChips({ times, value, onChange, label, size = 'sm', prices, multiple }: Props) {
  const isOn = (time: string) => (multiple ? multiple.values.includes(time) : value === time)
  const full = multiple ? multiple.values.length >= multiple.max : false
  const toggle = (time: string) => {
    if (!multiple) return onChange(time)
    const on = multiple.values.includes(time)
    multiple.onChange(on ? multiple.values.filter((t) => t !== time) : [...multiple.values, time].sort())
  }
  return (
    <div role={multiple ? 'group' : 'radiogroup'} aria-label={label} className="flex flex-wrap gap-2">
      {times.map((time) => (
        <button
          key={time}
          type="button"
          role={multiple ? 'checkbox' : 'radio'}
          aria-checked={isOn(time)}
          // Con el máximo elegido, solo se pueden quitar horas.
          disabled={full && !isOn(time)}
          aria-label={prices?.[time] ? `${time}, ${prices[time]}` : undefined}
          onClick={() => toggle(time)}
          className={cn(
            'rounded-md border font-medium tabular-nums transition-colors',
            'focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:outline-none',
            size === 'lg' ? 'min-w-20 px-3 py-2 text-base' : 'px-2.5 py-1 text-sm',
            isOn(time)
              ? 'border-primary bg-primary text-primary-foreground'
              : 'bg-background hover:bg-accent hover:text-accent-foreground disabled:cursor-not-allowed disabled:opacity-50',
          )}
        >
          {prices?.[time] ? (
            <span className="grid leading-tight">
              <span>{time}</span>
              <span className="text-xs font-normal opacity-80">{prices[time]}</span>
            </span>
          ) : (
            time
          )}
        </button>
      ))}
    </div>
  )
}
