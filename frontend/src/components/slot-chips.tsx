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
}

/** Horas disponibles como grupo de opciones accesible (radiogroup). */
export function SlotChips({ times, value, onChange, label, size = 'sm', prices }: Props) {
  return (
    <div role="radiogroup" aria-label={label} className="flex flex-wrap gap-2">
      {times.map((time) => (
        <button
          key={time}
          type="button"
          role="radio"
          aria-checked={value === time}
          aria-label={prices?.[time] ? `${time}, ${prices[time]}` : undefined}
          onClick={() => onChange(time)}
          className={cn(
            'rounded-md border font-medium tabular-nums transition-colors',
            'focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:outline-none',
            size === 'lg' ? 'min-w-20 px-3 py-2 text-base' : 'px-2.5 py-1 text-sm',
            value === time
              ? 'border-primary bg-primary text-primary-foreground'
              : 'bg-background hover:bg-accent hover:text-accent-foreground',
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
