import { zodResolver } from '@hookform/resolvers/zod'
import { ArrowLeft, Check, Clock, UserRound } from 'lucide-react'
import { useState } from 'react'
import { useForm } from 'react-hook-form'
import { Link, useParams } from 'react-router'
import { z } from 'zod'
import { FormField } from '@/components/form-field'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { ApiError } from '@/shared/api/client'
import { applyServerErrors } from '@/shared/forms/server-errors'
import { formatDateTime, formatTime, todayIn } from '@/shared/lib/datetime'
import { formatMoney } from '@/shared/lib/money'
import {
  type PublicBookingCreated,
  type PublicProfile,
  type PublicService,
  manageLink,
  useCreatePublicBooking,
  usePublicAvailability,
  usePublicProfile,
} from './api'
import { type Vocabulary, vocabularyFor } from '@/shared/lib/vocabulary'
import { BusinessHeader } from './BusinessHeader'
import { DayTimePicker, type DayTimePickerProps } from './DayTimePicker'
import { PublicLayout } from './PublicLayout'

export function PublicBookingPage() {
  const { slug = '' } = useParams()
  const { data, isPending, isError, error } = usePublicProfile(slug)

  if (isPending) {
    return (
      <PublicLayout title="Cargando…">
        <p className="text-sm text-muted-foreground">Cargando…</p>
      </PublicLayout>
    )
  }
  if (isError || !data) {
    const notFound = error instanceof ApiError && error.status === 404
    return (
      <PublicLayout title={notFound ? 'Página no disponible' : 'No disponible'}>
        <FormAlert
          message={
            notFound
              ? 'Esta página de reservas no existe o todavía no está activa. Revisa la dirección.'
              : 'No se pudo cargar la página. Inténtalo de nuevo en unos minutos.'
          }
        />
      </PublicLayout>
    )
  }
  return <BookingFlow slug={slug} profile={data} />
}

type Step = 'service' | 'employee' | 'time' | 'details'
const allSteps = (v: Vocabulary): { id: Step; label: string }[] => [
  { id: 'service', label: v.Service },
  { id: 'employee', label: v.whoStep },
  { id: 'time', label: 'Día y hora' },
  { id: 'details', label: 'Tus datos' },
]

function BookingFlow({ slug, profile }: { slug: string; profile: PublicProfile }) {
  const { business, services, employees } = profile
  const v = vocabularyFor(business.business_type)
  const ALL_STEPS = allSteps(v)
  const [step, setStep] = useState<Step>('service')
  const [serviceId, setServiceId] = useState('')
  const [employeeId, setEmployeeId] = useState('') // '' = cualquiera
  const [date, setDate] = useState(() => todayIn(business.timezone))
  // Horas elegidas el mismo día (varias si el negocio lo permite, F7.3), en orden.
  const [times, setTimes] = useState<string[]>([])
  const time = times[0] ?? ''
  const setTime = (t: string) => setTimes(t ? [t] : [])
  const maxSlots = Math.max(1, business.max_public_slots)
  // Precio de la hora elegida (con tarifas por franja puede no ser el base).
  const [slotPrice, setSlotPrice] = useState<number | null>(null)
  const [created, setCreated] = useState<PublicBookingCreated | null>(null)

  const service = services.find((s) => s.id === serviceId)
  // Con un solo profesional para el servicio (o en todo el negocio) no se pregunta «¿Con quién?».
  const choosesEmployee = service ? service.employee_ids.length > 1 : employees.length > 1
  const STEPS = choosesEmployee ? ALL_STEPS : ALL_STEPS.filter((s) => s.id !== 'employee')
  const stepIndex = STEPS.findIndex((s) => s.id === step)
  const onlyEmployee =
    service?.employee_ids.length === 1 ? employees.find((e) => e.id === service.employee_ids[0]) : undefined
  const employeeName =
    employees.find((e) => e.id === employeeId)?.display_name ?? onlyEmployee?.display_name ?? v.anyResource
  const header = <BusinessHeader profile={profile} />

  if (created) {
    return (
      <PublicLayout title={business.name} header={header}>
        <Confirmation slug={slug} booking={created} vocabulary={v} />
      </PublicLayout>
    )
  }

  if (services.length === 0) {
    return (
      <PublicLayout title={business.name} header={header}>
        <FormAlert message="Este negocio todavía no acepta reservas online." />
      </PublicLayout>
    )
  }

  return (
    <PublicLayout title={business.name} header={header}>
      <ol
        aria-label="Pasos"
        className={`mb-6 grid gap-2 text-xs ${STEPS.length === 4 ? 'grid-cols-4' : 'grid-cols-3'}`}
      >
        {STEPS.map((s, i) => (
          <li
            key={s.id}
            aria-current={s.id === step ? 'step' : undefined}
            className={
              i <= stepIndex
                ? 'border-t-2 border-primary pt-1.5 font-medium'
                : 'border-t-2 pt-1.5 text-muted-foreground'
            }
          >
            {s.label}
          </li>
        ))}
      </ol>

      {stepIndex > 0 && (
        <button
          type="button"
          onClick={() => setStep(STEPS[stepIndex - 1]?.id ?? 'service')}
          className="mb-4 inline-flex items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
        >
          <ArrowLeft aria-hidden="true" className="size-4" />
          Atrás
        </button>
      )}

      {step === 'service' && (
        <section aria-labelledby="step-service" className="grid gap-3">
          <h2 id="step-service" className="text-lg font-semibold">
            {v.whatQuestion}
          </h2>
          <ul className="grid gap-2">
            {services.map((s) => (
              <li key={s.id}>
                <button
                  type="button"
                  onClick={() => {
                    setServiceId(s.id)
                    setEmployeeId('')
                    setTime('')
                    setStep(s.employee_ids.length > 1 ? 'employee' : 'time')
                  }}
                  className="flex w-full items-center gap-4 rounded-xl border bg-card p-4 text-left transition-colors hover:border-primary focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:outline-none"
                >
                  <span className="min-w-0 flex-1">
                    <span className="block font-medium">{s.name}</span>
                    {s.description && (
                      <span className="block text-sm text-muted-foreground">{s.description}</span>
                    )}
                    <span className="mt-1 inline-flex items-center gap-1 text-xs text-muted-foreground">
                      <Clock aria-hidden="true" className="size-3.5" />
                      {s.duration_minutes} min
                    </span>
                  </span>
                  <span className="text-right font-semibold tabular-nums">
                    {hasRates(s) && (
                      <span className="block text-xs font-normal text-muted-foreground">desde</span>
                    )}
                    {formatMoney(
                      hasRates(s) ? (s.min_price_cents ?? s.price_cents) : s.price_cents,
                      business.currency,
                    )}
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}

      {step === 'employee' && service && (
        <section aria-labelledby="step-employee" className="grid gap-3">
          <h2 id="step-employee" className="text-lg font-semibold">
            {v.who}
          </h2>
          <ul className="grid gap-2 sm:grid-cols-2">
            {[
              { id: '', display_name: v.anyResource },
              ...employees.filter((e) => service.employee_ids.includes(e.id)),
            ].map((e) => (
              <li key={e.id || 'any'}>
                <button
                  type="button"
                  onClick={() => {
                    setEmployeeId(e.id)
                    setTime('')
                    setStep('time')
                  }}
                  className="flex w-full items-center gap-3 rounded-xl border bg-card p-4 text-left transition-colors hover:border-primary focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:outline-none"
                >
                  <span
                    aria-hidden="true"
                    className="grid size-9 place-items-center rounded-full bg-accent text-accent-foreground"
                  >
                    {e.id ? e.display_name.charAt(0).toUpperCase() : <UserRound className="size-4" />}
                  </span>
                  <span className="font-medium">{e.display_name}</span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}

      {step === 'time' && service && (
        <TimeStep
          slug={slug}
          timezone={business.timezone}
          maxDays={business.max_advance_days}
          serviceId={service.id}
          employeeId={employeeId}
          date={date}
          time={time}
          onDate={(d) => {
            setDate(d)
            setTime('')
          }}
          onTime={setTime}
          {...(maxSlots > 1 ? { multiple: { values: times, max: maxSlots, onChange: setTimes } } : {})}
          times={times}
          priceCurrency={hasRates(service) ? business.currency : undefined}
          onNext={(price) => {
            setSlotPrice(price)
            setStep('details')
          }}
          summary={{
            service: service.name,
            basePrice: service.price_cents,
            currency: business.currency,
            minutes: service.duration_minutes,
            employee: employeeName,
          }}
        />
      )}

      {step === 'details' && service && time && (
        <DetailsStep
          slug={slug}
          summary={`${service.name} · ${employeeName} · ${longDate(date)}, ${joinTimes(times)} · ${formatMoney(slotPrice ?? service.price_cents, business.currency)}`}
          input={{
            service_id: service.id,
            ...(employeeId ? { employee_id: employeeId } : {}),
            starts_at: `${date}T${time}`,
            ...(times.length > 1 ? { extra_starts_at: times.slice(1).map((t) => `${date}T${t}`) } : {}),
          }}
          onBooked={setCreated}
          onSlotTaken={() => {
            setTime('')
            setStep('time')
          }}
        />
      )}
    </PublicLayout>
  )
}

/** «martes 23 de diciembre» para una fecha local AAAA-MM-DD. */
function longDate(date: string) {
  return new Intl.DateTimeFormat('es', {
    weekday: 'long',
    day: 'numeric',
    month: 'long',
    timeZone: 'UTC',
  }).format(new Date(`${date}T12:00:00Z`))
}

/** El precio cambia según la hora (tarifas por franja). */
function hasRates(s: PublicService) {
  return (s.min_price_cents ?? s.price_cents) !== (s.max_price_cents ?? s.price_cents)
}

/** «18:00», «18:00 y 19:00», «17:00, 18:00 y 19:00». */
function joinTimes(times: string[]) {
  return times.length <= 1
    ? (times[0] ?? '')
    : `${times.slice(0, -1).join(', ')} y ${times[times.length - 1]}`
}

type TimeStepProps = DayTimePickerProps & {
  /** Todas las horas elegidas (la primera es `time`). */
  times: string[]
  onNext: (priceCents: number) => void
  summary: { service: string; basePrice: number; currency: string; minutes: number; employee: string }
}

function TimeStep({ onNext, summary, times, ...picker }: TimeStepProps) {
  // Misma consulta que el selector (la caché la comparte): precio de la hora elegida.
  const { data } = usePublicAvailability(picker.slug, {
    serviceId: picker.serviceId,
    date: picker.date,
    ...(picker.employeeId ? { employeeId: picker.employeeId } : {}),
  })
  // Total de las horas elegidas, cada una con el precio de su franja.
  const priceOf = (t: string) =>
    data?.slots.find((s) => formatTime(s.starts_at, data.timezone) === t)?.price_cents ?? summary.basePrice
  const price = times.length > 0 ? times.reduce((sum, t) => sum + priceOf(t), 0) : summary.basePrice
  return (
    // En el móvil la barra del resumen queda fija abajo: hueco para que no tape las horas.
    <section aria-labelledby="step-time" className="grid gap-4 pb-28 sm:pb-0">
      <h2 id="step-time" className="text-lg font-semibold">
        Elige día y hora
      </h2>
      <DayTimePicker {...picker} />
      <div className="fixed inset-x-0 bottom-0 z-10 border-t bg-background/95 p-3 shadow-lg backdrop-blur sm:static sm:rounded-xl sm:border sm:p-4 sm:shadow-none">
        <div className="mx-auto flex max-w-2xl items-center gap-3">
          <div className="min-w-0 flex-1 text-sm" aria-live="polite">
            <p className="truncate font-medium">
              {summary.service} · {formatMoney(price, summary.currency)}
            </p>
            <p className="truncate text-muted-foreground">
              {times.length > 0
                ? `${longDate(picker.date)}, ${joinTimes(times)} · ${times.length > 1 ? `${times.length} × ` : ''}${summary.minutes} min`
                : `${summary.employee} · elige una hora`}
            </p>
          </div>
          <Button disabled={times.length === 0} onClick={() => onNext(price)}>
            Continuar
          </Button>
        </div>
      </div>
    </section>
  )
}

const detailsSchema = z.object({
  full_name: z.string().trim().min(1, 'Indica tu nombre').max(120, 'Máximo 120 caracteres'),
  phone: z.string().trim().min(6, 'Indica un teléfono válido').max(40, 'Máximo 40 caracteres'),
  email: z.union([z.literal(''), z.string().trim().email('Email no válido')]),
})
type DetailsValues = z.infer<typeof detailsSchema>

type DetailsStepProps = {
  slug: string
  summary: string
  input: { service_id: string; employee_id?: string; starts_at: string }
  onBooked: (b: PublicBookingCreated) => void
  onSlotTaken: () => void
}

function DetailsStep({ slug, summary, input, onBooked, onSlotTaken }: DetailsStepProps) {
  const create = useCreatePublicBooking(slug)
  const [formError, setFormError] = useState<string | null>(null)
  const {
    register,
    handleSubmit,
    setError,
    formState: { errors, isSubmitting },
  } = useForm<DetailsValues>({
    resolver: zodResolver(detailsSchema),
    defaultValues: { full_name: '', phone: '', email: '' },
  })

  const onSubmit = handleSubmit(async (customer) => {
    setFormError(null)
    try {
      onBooked(await create.mutateAsync({ ...input, customer }))
    } catch (error) {
      if (error instanceof ApiError && error.status === 409) {
        // Alguien reservó esa hora mientras tanto: volver a elegir.
        onSlotTaken()
        return
      }
      // Los errores del cliente llegan como "customer.phone": se llevan a su campo.
      if (error instanceof ApiError) {
        for (const f of error.fields) {
          const name = f.field.replace(/^customer\./, '') as keyof DetailsValues
          if (name in detailsSchema.shape) setError(name, { message: f.message })
        }
        if (error.fields.some((f) => f.field === 'starts_at')) return onSlotTaken()
      }
      setFormError(applyServerErrors(error, setError, []) ?? null)
    }
  })

  return (
    <section aria-labelledby="step-details" className="grid gap-4">
      <h2 id="step-details" className="text-lg font-semibold">
        Tus datos
      </h2>
      <p className="rounded-lg border bg-card px-3 py-2 text-sm">{summary}</p>
      <form onSubmit={onSubmit} noValidate className="grid gap-4">
        <FormAlert message={formError} />
        <FormField label="Nombre y apellidos" error={errors.full_name?.message}>
          <Input autoComplete="name" {...register('full_name')} />
        </FormField>
        <FormField
          label="Teléfono"
          error={errors.phone?.message}
          hint="El negocio lo usará si necesita contactarte."
        >
          <Input type="tel" autoComplete="tel" {...register('phone')} />
        </FormField>
        <FormField
          label="Email (opcional)"
          error={errors.email?.message}
          hint="Te enviaremos la confirmación."
        >
          <Input type="email" autoComplete="email" {...register('email')} />
        </FormField>
        <p className="text-sm text-muted-foreground">No pagas nada ahora: el pago se hace en el local.</p>
        <Button type="submit" disabled={isSubmitting} className="w-full">
          {isSubmitting ? 'Reservando…' : 'Confirmar reserva'}
        </Button>
      </form>
    </section>
  )
}

function Confirmation({
  slug,
  booking,
  vocabulary: v,
}: {
  slug: string
  booking: PublicBookingCreated
  vocabulary: Vocabulary
}) {
  const all = [booking, ...booking.also]
  const pending = all.some((b) => b.status === 'pending')
  const total = all.reduce((sum, b) => sum + b.price_cents, 0)
  return (
    <section aria-labelledby="confirmation" className="grid gap-4">
      <div className="grid justify-items-center gap-2 text-center">
        <span
          aria-hidden="true"
          className="grid size-12 place-items-center rounded-full bg-success/15 text-success"
        >
          <Check className="size-6" />
        </span>
        <h2 id="confirmation" className="text-xl font-semibold">
          {pending ? 'Solicitud enviada' : '¡Reserva confirmada!'}
        </h2>
        {pending && (
          <p className="text-sm text-muted-foreground">El negocio confirmará tu reserva en breve.</p>
        )}
      </div>
      {all.map((b) => (
        <dl key={b.id} className="grid gap-2 rounded-xl border bg-card p-4 text-sm">
          <div className="flex justify-between gap-4">
            <dt className="text-muted-foreground">{v.Service}</dt>
            <dd className="font-medium">{b.service_name}</dd>
          </div>
          <div className="flex justify-between gap-4">
            <dt className="text-muted-foreground">{v.whoStep}</dt>
            <dd className="font-medium">{b.employee_name}</dd>
          </div>
          <div className="flex justify-between gap-4">
            <dt className="text-muted-foreground">Cuándo</dt>
            <dd className="font-medium">{formatDateTime(b.starts_at, b.timezone)}</dd>
          </div>
          <div className="flex justify-between gap-4">
            <dt className="text-muted-foreground">Precio</dt>
            <dd className="font-medium">{formatMoney(b.price_cents, b.currency)}</dd>
          </div>
          {all.length > 1 && (
            <Link
              to={manageLink(slug, b.id, b.manage_token)}
              className="justify-self-start font-medium text-primary underline-offset-4 hover:underline"
            >
              Gestionar la reserva de las {formatTime(b.starts_at, b.timezone)}
            </Link>
          )}
        </dl>
      ))}
      {all.length > 1 && (
        <p className="flex justify-between rounded-xl border bg-card px-4 py-3 text-sm font-medium">
          <span>Total</span>
          <span className="tabular-nums">{formatMoney(total, booking.currency)}</span>
        </p>
      )}
      <p className="text-sm text-muted-foreground">El pago se hace en el local.</p>
      {all.length === 1 ? (
        <p className="text-sm text-muted-foreground">
          Guarda este enlace para ver o cancelar tu reserva:{' '}
          <Link
            to={manageLink(slug, booking.id, booking.manage_token)}
            className="font-medium text-primary underline-offset-4 hover:underline"
          >
            gestionar mi reserva
          </Link>
        </p>
      ) : (
        <p className="text-sm text-muted-foreground">
          Cada hora tiene su propio enlace para verla, cambiarla o cancelarla. También te llegan por email si
          lo dejaste.
        </p>
      )}
    </section>
  )
}
