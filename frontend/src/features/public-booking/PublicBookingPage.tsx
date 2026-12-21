import { zodResolver } from '@hookform/resolvers/zod'
import { ArrowLeft, Check, Clock, MapPin, Phone, UserRound } from 'lucide-react'
import { useState } from 'react'
import { useForm } from 'react-hook-form'
import { Link, useParams } from 'react-router'
import { z } from 'zod'
import { FormField } from '@/components/form-field'
import { SlotChips } from '@/components/slot-chips'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { ApiError } from '@/shared/api/client'
import { applyServerErrors } from '@/shared/forms/server-errors'
import { addDays, formatDateTime, formatTime, todayIn } from '@/shared/lib/datetime'
import { formatMoney } from '@/shared/lib/money'
import {
  type PublicBookingCreated,
  type PublicProfile,
  manageLink,
  useCreatePublicBooking,
  usePublicAvailability,
  usePublicProfile,
} from './api'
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
const STEPS: { id: Step; label: string }[] = [
  { id: 'service', label: 'Servicio' },
  { id: 'employee', label: 'Profesional' },
  { id: 'time', label: 'Día y hora' },
  { id: 'details', label: 'Tus datos' },
]

function BookingFlow({ slug, profile }: { slug: string; profile: PublicProfile }) {
  const { business, services, employees } = profile
  const [step, setStep] = useState<Step>('service')
  const [serviceId, setServiceId] = useState('')
  const [employeeId, setEmployeeId] = useState('') // '' = cualquiera
  const [date, setDate] = useState(() => todayIn(business.timezone))
  const [time, setTime] = useState('')
  const [created, setCreated] = useState<PublicBookingCreated | null>(null)

  const service = services.find((s) => s.id === serviceId)
  const employee = employees.find((e) => e.id === employeeId)
  const stepIndex = STEPS.findIndex((s) => s.id === step)

  const subtitle = (
    <span className="flex flex-wrap gap-x-4 gap-y-1">
      {business.address && (
        <span className="inline-flex items-center gap-1">
          <MapPin aria-hidden="true" className="size-3.5" />
          {business.address}
        </span>
      )}
      {business.phone && (
        <span className="inline-flex items-center gap-1">
          <Phone aria-hidden="true" className="size-3.5" />
          {business.phone}
        </span>
      )}
    </span>
  )

  if (created) {
    return (
      <PublicLayout title={business.name} subtitle={subtitle}>
        <Confirmation slug={slug} booking={created} />
      </PublicLayout>
    )
  }

  if (services.length === 0) {
    return (
      <PublicLayout title={business.name} subtitle={subtitle}>
        <FormAlert message="Este negocio todavía no acepta reservas online." />
      </PublicLayout>
    )
  }

  return (
    <PublicLayout title={business.name} subtitle={subtitle}>
      <ol aria-label="Pasos" className="mb-6 grid grid-cols-4 gap-2 text-xs">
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
            ¿Qué servicio quieres?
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
                    setStep('employee')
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
                  <span className="font-semibold tabular-nums">
                    {formatMoney(s.price_cents, business.currency)}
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
            ¿Con quién?
          </h2>
          <ul className="grid gap-2 sm:grid-cols-2">
            {[
              { id: '', display_name: 'Cualquiera disponible' },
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
          onNext={() => setStep('details')}
        />
      )}

      {step === 'details' && service && time && (
        <DetailsStep
          slug={slug}
          summary={`${service.name} · ${employee?.display_name ?? 'Cualquiera disponible'} · ${date} ${time}`}
          input={{
            service_id: service.id,
            ...(employeeId ? { employee_id: employeeId } : {}),
            starts_at: `${date}T${time}`,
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

type TimeStepProps = {
  slug: string
  timezone: string
  maxDays: number
  serviceId: string
  employeeId: string
  date: string
  time: string
  onDate: (date: string) => void
  onTime: (time: string) => void
  onNext: () => void
}

function TimeStep({
  slug,
  timezone,
  maxDays,
  serviceId,
  employeeId,
  date,
  time,
  onDate,
  onTime,
  onNext,
}: TimeStepProps) {
  const today = todayIn(timezone)
  const lastDay = addDays(today, maxDays)
  const days = Array.from({ length: Math.min(14, maxDays + 1) }, (_, i) => addDays(today, i))
  const { data, isFetching, isError } = usePublicAvailability(slug, {
    serviceId,
    date,
    ...(employeeId ? { employeeId } : {}),
  })
  const times = data?.slots.map((s) => formatTime(s.starts_at, data.timezone)) ?? []

  return (
    <section aria-labelledby="step-time" className="grid gap-4">
      <h2 id="step-time" className="text-lg font-semibold">
        Elige día y hora
      </h2>
      <div role="radiogroup" aria-label="Día" className="-mx-1 flex gap-2 overflow-x-auto px-1 pb-1">
        {days.map((d) => {
          const label = new Intl.DateTimeFormat('es', {
            weekday: 'short',
            day: 'numeric',
            timeZone: 'UTC',
          }).format(new Date(`${d}T12:00:00Z`))
          return (
            <button
              key={d}
              type="button"
              role="radio"
              aria-checked={d === date}
              onClick={() => onDate(d)}
              className={
                d === date
                  ? 'shrink-0 rounded-lg border border-primary bg-primary px-3 py-2 text-sm font-medium text-primary-foreground'
                  : 'shrink-0 rounded-lg border bg-background px-3 py-2 text-sm hover:bg-accent'
              }
            >
              {label}
            </button>
          )
        })}
      </div>
      <FormField label="Otra fecha">
        <Input
          type="date"
          min={today}
          max={lastDay}
          value={date}
          onChange={(e) => e.target.value && onDate(e.target.value)}
        />
      </FormField>

      <div aria-live="polite" aria-busy={isFetching}>
        {isError ? (
          <FormAlert message="No se pudieron cargar las horas. Inténtalo de nuevo." />
        ) : isFetching && !data ? (
          <p className="text-sm text-muted-foreground">Buscando horas libres…</p>
        ) : times.length === 0 ? (
          <p className="text-sm text-muted-foreground">No quedan horas libres este día. Prueba con otro.</p>
        ) : (
          <SlotChips times={times} value={time} onChange={onTime} label="Horas disponibles" size="lg" />
        )}
      </div>

      <Button className="w-full sm:w-auto sm:justify-self-end" disabled={!time} onClick={onNext}>
        Continuar
      </Button>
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
        <Button type="submit" disabled={isSubmitting} className="w-full">
          {isSubmitting ? 'Reservando…' : 'Confirmar reserva'}
        </Button>
      </form>
    </section>
  )
}

function Confirmation({ slug, booking }: { slug: string; booking: PublicBookingCreated }) {
  const pending = booking.status === 'pending'
  const link = manageLink(slug, booking.id, booking.manage_token)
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
      <dl className="grid gap-2 rounded-xl border bg-card p-4 text-sm">
        <div className="flex justify-between gap-4">
          <dt className="text-muted-foreground">Servicio</dt>
          <dd className="font-medium">{booking.service_name}</dd>
        </div>
        <div className="flex justify-between gap-4">
          <dt className="text-muted-foreground">Profesional</dt>
          <dd className="font-medium">{booking.employee_name}</dd>
        </div>
        <div className="flex justify-between gap-4">
          <dt className="text-muted-foreground">Cuándo</dt>
          <dd className="font-medium">{formatDateTime(booking.starts_at, booking.timezone)}</dd>
        </div>
        <div className="flex justify-between gap-4">
          <dt className="text-muted-foreground">Precio</dt>
          <dd className="font-medium">{formatMoney(booking.price_cents, booking.currency)}</dd>
        </div>
      </dl>
      <p className="text-sm text-muted-foreground">
        Guarda este enlace para ver o cancelar tu reserva:{' '}
        <Link to={link} className="font-medium text-primary underline-offset-4 hover:underline">
          gestionar mi reserva
        </Link>
      </p>
    </section>
  )
}
