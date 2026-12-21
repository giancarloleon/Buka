import { formatMoney } from '@/shared/lib/money'
import type { Breakdown } from './api'

type Props = { title: string; items: Breakdown[]; currency: string; empty: string }

/**
 * Ranking con barras horizontales finas (una serie). El número va al final de
 * la barra; los ingresos, en el texto de la fila.
 */
export function RankedBars({ title, items, currency, empty }: Props) {
  const max = Math.max(...items.map((i) => i.bookings), 1)
  return (
    <section aria-label={title} className="grid gap-3">
      <h3 className="text-sm font-semibold">{title}</h3>
      {items.length === 0 ? (
        <p className="text-sm text-muted-foreground">{empty}</p>
      ) : (
        <ol className="grid gap-2.5">
          {items.slice(0, 5).map((item) => (
            <li key={item.id} className="grid gap-1">
              <div className="flex justify-between gap-3 text-sm">
                <span className="truncate">{item.name}</span>
                <span className="shrink-0 text-muted-foreground tabular-nums">
                  {formatMoney(item.revenue_cents, currency)}
                </span>
              </div>
              <div className="flex items-center gap-2">
                <div className="h-2 flex-1 rounded-full bg-muted" aria-hidden="true">
                  <div
                    className="h-2 rounded-full bg-primary"
                    style={{ width: `${(item.bookings / max) * 100}%` }}
                  />
                </div>
                <span className="w-8 text-right text-xs font-medium tabular-nums">
                  {item.bookings}
                  <span className="sr-only"> reservas</span>
                </span>
              </div>
            </li>
          ))}
        </ol>
      )}
    </section>
  )
}
