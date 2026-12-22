import { ChevronLeft, ChevronRight } from 'lucide-react'
import { useState } from 'react'
import { cn } from 'cn'
import { NativeSelect } from '@/components/native-select'
import { UnlinkedNotice } from '@/components/unlinked-notice'
import { useIsUnlinkedEmployee, useVocabulary } from '@/features/auth/api'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { useBusinessHours, useMainBranch } from '@/features/branches/api'
import { type Booking, type BookingStatus, useBookings } from '@/features/bookings/api'
import { CancelBookingDialog, RescheduleDialog } from '@/features/bookings/BookingActionsDialogs'
import { BookingRow } from '@/features/bookings/BookingRow'
import { startOfWeek } from '@/features/dashboard/periods'
import { useEmployees } from '@/features/employees/api'
import { addDays, formatTime, todayIn } from '@/shared/lib/datetime'
import { layoutDay, toMinutes, visibleHours } from './layout'
import { usePageTitle } from '@/shared/lib/use-page-title'

const HOUR_PX = 48

const blockStyles: Record<BookingStatus, string> = {
  pending: 'border-warning bg-warning/15',
  confirmed: 'border-primary bg-primary/10',
  completed: 'border-success bg-success/15',
  no_show: 'border-destructive bg-destructive/10',
  cancelled: 'border-border bg-muted',
}

export function WeekCalendarPage() {
  usePageTitle('Calendario')
  const { data: branch, isPending } = useMainBranch()
  const unlinked = useIsUnlinkedEmployee()
  if (unlinked) return <UnlinkedNotice />
  // La semana "actual" depende de la zona de la sucursal: se espera a conocerla.
  if (isPending || !branch) return <p className="text-sm text-muted-foreground">Cargando…</p>
  return <WeekCalendar branchId={branch.id} timezone={branch.timezone} />
}

function WeekCalendar({ branchId, timezone }: { branchId: string; timezone: string }) {
  const v = useVocabulary()
  const today = todayIn(timezone)
  const [weekStart, setWeekStart] = useState(() => startOfWeek(today))
  const [employeeId, setEmployeeId] = useState('')
  const [selected, setSelected] = useState<Booking | null>(null)
  const [rescheduling, setRescheduling] = useState<Booking | null>(null)
  const [cancelling, setCancelling] = useState<Booking | null>(null)

  const days = Array.from({ length: 7 }, (_, i) => addDays(weekStart, i))
  const { data: employees = [] } = useEmployees()
  const { data: hours } = useBusinessHours(branchId)
  const { data, isPending, isError } = useBookings({
    from: `${addDays(weekStart, -1)}T00:00:00Z`,
    to: `${addDays(weekStart, 8)}T00:00:00Z`,
    ...(employeeId ? { employeeId } : {}),
  })

  // Reservas visibles por día local, con minutos desde medianoche local.
  const byDay = new Map<string, (Booking & { start: number; end: number })[]>()
  for (const b of data ?? []) {
    if (b.status === 'cancelled') continue
    const date = todayIn(b.timezone, new Date(b.starts_at))
    if (!days.includes(date)) continue
    const start = toMinutes(formatTime(b.starts_at, b.timezone))
    const end = Math.max(start + 15, toMinutes(formatTime(b.ends_at, b.timezone)) || 24 * 60)
    byDay.set(date, [...(byDay.get(date) ?? []), { ...b, start, end }])
  }
  const all = [...byDay.values()].flat()
  const range = visibleHours(
    (hours?.intervals ?? []).map((i) => toMinutes(i.opens_at)),
    (hours?.intervals ?? []).map((i) => toMinutes(i.closes_at)),
    all,
  )
  const hourMarks = Array.from({ length: range.to - range.from }, (_, i) => range.from + i)
  const height = (range.to - range.from) * HOUR_PX

  const weekLabel = new Intl.DateTimeFormat('es', { day: 'numeric', month: 'long', timeZone: 'UTC' })

  return (
    <div className="grid gap-4">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">Calendario</h1>
          <p className="text-sm text-muted-foreground">
            Semana del {weekLabel.format(new Date(`${weekStart}T12:00:00Z`))} al{' '}
            {weekLabel.format(new Date(`${addDays(weekStart, 6)}T12:00:00Z`))}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Button
            variant="outline"
            size="icon"
            aria-label="Semana anterior"
            onClick={() => setWeekStart(addDays(weekStart, -7))}
          >
            <ChevronLeft aria-hidden="true" />
          </Button>
          <Button
            variant="outline"
            onClick={() => setWeekStart(startOfWeek(today))}
            disabled={weekStart === startOfWeek(today)}
          >
            Esta semana
          </Button>
          <Button
            variant="outline"
            size="icon"
            aria-label="Semana siguiente"
            onClick={() => setWeekStart(addDays(weekStart, 7))}
          >
            <ChevronRight aria-hidden="true" />
          </Button>
          <NativeSelect
            aria-label={v.Resource}
            className="w-48"
            value={employeeId}
            onChange={(e) => setEmployeeId(e.target.value)}
          >
            <option value="">{v.allResources}</option>
            {employees.map((e) => (
              <option key={e.id} value={e.id}>
                {e.display_name}
              </option>
            ))}
          </NativeSelect>
        </div>
      </div>

      {isError && <FormAlert message="No se pudieron cargar las reservas." />}
      {isPending && <p className="text-sm text-muted-foreground">Cargando reservas…</p>}

      <div className="overflow-x-auto rounded-xl border bg-card">
        <div className="grid min-w-[760px] grid-cols-[3.5rem_repeat(7,minmax(0,1fr))]">
          {/* Cabecera */}
          <div className="border-b" />
          {days.map((d) => (
            <div
              key={d}
              className={cn(
                'border-b border-l px-2 py-2 text-center text-sm first-letter:uppercase',
                d === today && 'font-semibold text-primary',
              )}
            >
              {new Intl.DateTimeFormat('es', { weekday: 'short', day: 'numeric', timeZone: 'UTC' }).format(
                new Date(`${d}T12:00:00Z`),
              )}
            </div>
          ))}

          {/* Columna de horas */}
          <div className="relative" style={{ height }} aria-hidden="true">
            {hourMarks.map((h, i) => (
              <span
                key={h}
                className="absolute right-2 -translate-y-1/2 text-[11px] text-muted-foreground tabular-nums"
                style={{ top: i * HOUR_PX }}
              >
                {i === 0 ? '' : `${String(h).padStart(2, '0')}:00`}
              </span>
            ))}
          </div>

          {/* Días */}
          {days.map((d) => (
            <section
              key={d}
              aria-label={new Intl.DateTimeFormat('es', {
                weekday: 'long',
                day: 'numeric',
                month: 'long',
                timeZone: 'UTC',
              }).format(new Date(`${d}T12:00:00Z`))}
              className={cn('relative border-l', d === today && 'bg-accent/30')}
              style={{ height }}
            >
              {hourMarks.map((h, i) => (
                <div
                  key={h}
                  className="absolute inset-x-0 border-t border-border/60"
                  style={{ top: i * HOUR_PX }}
                />
              ))}
              {layoutDay(byDay.get(d) ?? []).map((b) => {
                const top = ((b.start - range.from * 60) / 60) * HOUR_PX
                const blockHeight = Math.max(((b.end - b.start) / 60) * HOUR_PX - 2, 18)
                return (
                  <button
                    key={b.id}
                    type="button"
                    onClick={() => setSelected(b)}
                    className={cn(
                      'absolute overflow-hidden rounded-md border-l-4 px-1.5 py-0.5 text-left text-xs',
                      'hover:z-10 hover:shadow-md focus-visible:z-10 focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:outline-none',
                      blockStyles[b.status],
                    )}
                    style={{
                      top,
                      height: blockHeight,
                      left: `calc(${(b.lane / b.lanes) * 100}% + 2px)`,
                      width: `calc(${100 / b.lanes}% - 4px)`,
                    }}
                    aria-label={`${formatTime(b.starts_at, b.timezone)} ${b.customer_name}, ${b.service_name} con ${b.employee_name}`}
                  >
                    <span className="block truncate font-medium tabular-nums">
                      {formatTime(b.starts_at, b.timezone)} {b.customer_name}
                    </span>
                    {blockHeight > 32 && (
                      <span className="block truncate text-muted-foreground">
                        {b.service_name}
                        {!employeeId && ` · ${b.employee_name}`}
                      </span>
                    )}
                  </button>
                )
              })}
            </section>
          ))}
        </div>
      </div>

      <Dialog open={selected !== null} onOpenChange={(open) => !open && setSelected(null)}>
        <DialogContent className="sm:max-w-xl">
          <DialogHeader>
            <DialogTitle>Reserva</DialogTitle>
          </DialogHeader>
          {selected && (
            <ul className="-mx-4 divide-y">
              <BookingRow
                booking={(data ?? []).find((b) => b.id === selected.id) ?? selected}
                showDate
                onReschedule={(b) => {
                  setSelected(null)
                  setRescheduling(b)
                }}
                onCancel={(b) => {
                  setSelected(null)
                  setCancelling(b)
                }}
              />
            </ul>
          )}
        </DialogContent>
      </Dialog>
      <RescheduleDialog booking={rescheduling} onClose={() => setRescheduling(null)} />
      <CancelBookingDialog booking={cancelling} onClose={() => setCancelling(null)} />
    </div>
  )
}
