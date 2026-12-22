import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { useVocabulary } from '@/features/auth/api'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { useBilling } from '@/features/billing/api'
import {
  changeText,
  type Occupancy,
  occupancyPercent,
  pointsChange,
  useComparison,
  useOccupancy,
} from './api'
import { OccupancyHeatmap } from './OccupancyHeatmap'
import { ProOnlyCard } from './ProOnlyCard'

function hoursText(minutes: number): string {
  const h = minutes / 60
  return `${Number.isInteger(h) ? h : h.toFixed(1).replace('.', ',')} h`
}

/**
 * Ocupación del periodo (F8.1, plan Pro): qué parte del horario abierto se
 * reservó, por recurso y por día y hora. En Free, una invitación a pasar a Pro.
 */
type Range = { from: string; to: string }

export function OccupancySection({ range, previous }: { range: Range; previous: Range & { label: string } }) {
  const { data: billing } = useBilling()
  const allowed = billing?.limits.analytics === true
  const { data, isPending, isError } = useOccupancy(range, allowed)
  const { data: cmp } = useComparison(range, previous, allowed)
  const vs = cmp
    ? changeText(
        pointsChange(
          [cmp.current.occupancy.booked_minutes, cmp.current.occupancy.open_minutes],
          [cmp.previous.occupancy.booked_minutes, cmp.previous.occupancy.open_minutes],
        ),
        'pts',
        previous.label,
      )
    : undefined

  if (!billing) return null
  if (!allowed) {
    return (
      <ProOnlyCard
        title="Ocupación"
        description="Descubre qué horas se llenan y cuáles quedan libres, por día de la semana."
      />
    )
  }

  return (
    <Card>
      <CardHeader>
        <CardTitle>Ocupación</CardTitle>
        <CardDescription>
          Parte del horario abierto que está reservada, sin contar los bloqueos.
        </CardDescription>
      </CardHeader>
      <CardContent>
        {isError && <FormAlert message="No se pudo cargar la ocupación." />}
        {isPending || !data ? (
          <p className="text-sm text-muted-foreground">Cargando ocupación…</p>
        ) : (
          <OccupancyBody data={data} vs={vs} />
        )}
      </CardContent>
    </Card>
  )
}

function OccupancyBody({ data, vs }: { data: Occupancy; vs: string | undefined }) {
  const v = useVocabulary()
  const { open_minutes: open, booked_minutes: booked } = data.totals
  return (
    <div className="grid gap-6 lg:grid-cols-[minmax(0,1fr)_minmax(0,2fr)]">
      <div className="grid content-start gap-4">
        <div className="grid gap-0.5">
          <p className="text-3xl font-semibold tabular-nums">{occupancyPercent(booked, open)}</p>
          <p className="text-xs text-muted-foreground">
            {hoursText(booked)} reservadas de {hoursText(open)} abiertas
          </p>
          {vs && <p className="text-xs text-muted-foreground">{vs}</p>}
        </div>
        <section aria-label={v.occupancyByResource} className="grid gap-3">
          <h3 className="text-sm font-semibold">{v.occupancyByResource}</h3>
          {data.by_resource.length === 0 ? (
            <p className="text-sm text-muted-foreground">Sin recursos activos.</p>
          ) : (
            <ol className="grid gap-2.5">
              {data.by_resource.map((r) => {
                const ratio = r.open_minutes === 0 ? 0 : r.booked_minutes / r.open_minutes
                return (
                  <li key={r.id} className="grid gap-1">
                    <div className="flex justify-between gap-3 text-sm">
                      <span className="truncate">{r.name}</span>
                      <span className="shrink-0 font-medium tabular-nums">
                        {occupancyPercent(r.booked_minutes, r.open_minutes)}
                      </span>
                    </div>
                    <div className="h-2 rounded-full bg-muted" aria-hidden="true">
                      <div className="h-2 rounded-full bg-primary" style={{ width: `${ratio * 100}%` }} />
                    </div>
                  </li>
                )
              })}
            </ol>
          )}
        </section>
      </div>
      <section aria-label="Ocupación por día y hora" className="grid content-start gap-3">
        <h3 className="text-sm font-semibold">Por día y hora</h3>
        <OccupancyHeatmap cells={data.heatmap} />
      </section>
    </div>
  )
}
