import { Check, X } from 'lucide-react'
import { useState } from 'react'
import { toast } from 'sonner'
import { FormField } from '@/components/form-field'
import { NativeSelect } from '@/components/native-select'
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
import { useMe, useVocabulary } from '@/features/auth/api'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { useCustomers } from '@/features/customers/api'
import { CustomerPicker, type NewCustomer } from '@/features/customers/CustomerPicker'
import { useEmployees } from '@/features/employees/api'
import { useServices } from '@/features/services/api'
import { ApiError } from '@/shared/api/client'
import { addDays } from '@/shared/lib/datetime'
import { type SeriesDate, type SeriesPattern, useCreateSeries, usePreviewSeries } from './api'

const WEEKS = [4, 8, 12, 16, 26]

function weekdayName(date: string) {
  return new Intl.DateTimeFormat('es', { weekday: 'long', timeZone: 'UTC' }).format(
    new Date(`${date}T12:00:00Z`),
  )
}

function longDate(date: string) {
  return new Intl.DateTimeFormat('es', {
    weekday: 'long',
    day: 'numeric',
    month: 'long',
    timeZone: 'UTC',
  }).format(new Date(`${date}T12:00:00Z`))
}

type Props = { open: boolean; onOpenChange: (open: boolean) => void; today: string }

/** La misma hora cada semana: se comprueban las fechas y se reservan las libres. */
export function NewSeriesDialog({ open, onOpenChange, today }: Props) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[92svh] overflow-y-auto sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Nueva reserva fija</DialogTitle>
          <DialogDescription>
            Para clientes habituales: la misma hora cada semana. Las semanas ocupadas se saltan.
          </DialogDescription>
        </DialogHeader>
        {open && <SeriesForm today={today} onDone={() => onOpenChange(false)} />}
      </DialogContent>
    </Dialog>
  )
}

function SeriesForm({ today, onDone }: { today: string; onDone: () => void }) {
  const v = useVocabulary()
  const { data: me } = useMe()
  const { data: services = [] } = useServices()
  const { data: employees = [] } = useEmployees()
  const preview = usePreviewSeries()
  const create = useCreateSeries()

  // Un empleado (de barbería o peluquería) solo crea series en su propia agenda.
  const ownEmployeeId = me?.tenant?.employee_id ?? null
  const bookable = services.filter((s) => s.is_active && s.employee_ids.length > 0)
  const [serviceId, setServiceId] = useState('')
  // Sin elección (o mientras cargan), la primera reservable.
  const service = bookable.find((s) => s.id === serviceId) ?? bookable[0]
  const eligible = employees.filter(
    (e) => e.is_active && service?.employee_ids.includes(e.id) && (!ownEmployeeId || e.id === ownEmployeeId),
  )
  const [employeeId, setEmployeeId] = useState('')
  const resource = eligible.find((e) => e.id === employeeId) ?? eligible[0]
  const [firstDate, setFirstDate] = useState(addDays(today, 1))
  const [startTime, setStartTime] = useState('20:00')
  const [weeks, setWeeks] = useState(8)
  const [customerMode, setCustomerMode] = useState<'existing' | 'new'>('new')
  const [search, setSearch] = useState('')
  const [customerId, setCustomerId] = useState('')
  const [newCustomer, setNewCustomer] = useState<NewCustomer>({ full_name: '', phone: '', email: '' })
  const { data: customers = [] } = useCustomers(search)
  const [dates, setDates] = useState<SeriesDate[] | null>(null)
  const [errors, setErrors] = useState<Record<string, string>>({})
  const [formError, setFormError] = useState<string | null>(null)

  // Cualquier cambio en el patrón invalida la comprobación anterior.
  const change =
    <T,>(set: (value: T) => void) =>
    (value: T) => {
      set(value)
      setDates(null)
    }

  const pattern = (): SeriesPattern | null =>
    service && resource
      ? {
          service_id: service.id,
          employee_id: resource.id,
          first_date: firstDate,
          start_time: startTime,
          weeks,
        }
      : null

  const onPreview = async () => {
    setFormError(null)
    const p = pattern()
    if (!p) return setFormError(`Elige ${v.Service.toLowerCase()} y ${v.Resource.toLowerCase()}.`)
    try {
      setDates((await preview.mutateAsync(p)).dates)
    } catch (error) {
      setFormError(error instanceof ApiError ? error.message : 'No se pudieron comprobar las fechas')
    }
  }

  const available = dates?.filter((d) => d.available).length ?? 0

  const onCreate = async () => {
    const p = pattern()
    if (!p) return
    const errs: Record<string, string> = {}
    if (customerMode === 'existing' && !customerId) errs.customer_id = 'Elige un cliente o crea uno nuevo'
    if (customerMode === 'new' && !newCustomer.full_name.trim())
      errs['customer.full_name'] = 'Indica el nombre'
    setErrors(errs)
    if (Object.keys(errs).length > 0) return
    try {
      const result = await create.mutateAsync({
        ...p,
        ...(customerMode === 'existing' ? { customer_id: customerId } : { customer: newCustomer }),
      })
      toast.success(
        result.skipped.length > 0
          ? `Reserva fija creada: ${result.created.length} fechas (${result.skipped.length} saltadas)`
          : `Reserva fija creada: ${result.created.length} fechas`,
      )
      onDone()
    } catch (error) {
      if (error instanceof ApiError && error.fields.length > 0) {
        setErrors(Object.fromEntries(error.fields.map((f) => [f.field, f.message])))
      }
      setFormError(error instanceof ApiError ? error.message : 'No se pudo crear la reserva fija')
    }
  }

  if (bookable.length === 0) {
    return <FormAlert message={`Primero crea alguna ficha en ${v.Services} y asígnala.`} />
  }

  return (
    <div className="grid gap-4">
      <FormAlert message={formError} />
      <div className="grid gap-4 sm:grid-cols-2">
        <FormField label={v.Service}>
          <NativeSelect value={service?.id ?? ''} onChange={(e) => change(setServiceId)(e.target.value)}>
            {bookable.map((s) => (
              <option key={s.id} value={s.id}>
                {s.name} ({s.duration_minutes} min)
              </option>
            ))}
          </NativeSelect>
        </FormField>
        <FormField label={v.Resource}>
          <NativeSelect value={resource?.id ?? ''} onChange={(e) => change(setEmployeeId)(e.target.value)}>
            {eligible.map((e) => (
              <option key={e.id} value={e.id}>
                {e.display_name}
              </option>
            ))}
          </NativeSelect>
        </FormField>
        <FormField label="Primera fecha" hint={`Se repite cada ${weekdayName(firstDate)}.`}>
          <Input
            type="date"
            min={today}
            value={firstDate}
            onChange={(e) => change(setFirstDate)(e.target.value)}
          />
        </FormField>
        <FormField label="Hora">
          <Input type="time" value={startTime} onChange={(e) => change(setStartTime)(e.target.value)} />
        </FormField>
        <FormField label="Durante">
          <NativeSelect value={weeks} onChange={(e) => change(setWeeks)(Number(e.target.value))}>
            {WEEKS.map((w) => (
              <option key={w} value={w}>
                {w} semanas
              </option>
            ))}
          </NativeSelect>
        </FormField>
      </div>

      <Button
        variant="outline"
        className="justify-self-start"
        onClick={onPreview}
        disabled={preview.isPending}
      >
        {preview.isPending ? 'Comprobando…' : 'Comprobar fechas'}
      </Button>

      {dates && (
        <div className="grid gap-2">
          <p className="text-sm font-medium" aria-live="polite">
            {available === dates.length
              ? `Las ${dates.length} fechas están libres.`
              : `${available} de ${dates.length} fechas libres; las demás se saltarán.`}
          </p>
          <ul aria-label="Fechas de la reserva fija" className="grid max-h-52 gap-1 overflow-y-auto text-sm">
            {dates.map((d) => (
              <li key={d.date} className="flex items-start gap-2">
                {d.available ? (
                  <Check aria-hidden="true" className="mt-0.5 size-4 shrink-0 text-success" />
                ) : (
                  <X aria-hidden="true" className="mt-0.5 size-4 shrink-0 text-destructive" />
                )}
                <span className={d.available ? '' : 'text-muted-foreground line-through'}>
                  <span className="capitalize">{longDate(d.date)}</span>, {startTime}
                </span>
                {!d.available && d.reason && (
                  <span className="text-xs text-muted-foreground">· {d.reason}</span>
                )}
                <span className="sr-only">{d.available ? 'libre' : 'se salta'}</span>
              </li>
            ))}
          </ul>
        </div>
      )}

      {dates && available > 0 && (
        <CustomerPicker
          mode={customerMode}
          onMode={setCustomerMode}
          search={search}
          onSearch={setSearch}
          customers={customers}
          customerId={customerId}
          onCustomerId={setCustomerId}
          newCustomer={newCustomer}
          onNewCustomer={setNewCustomer}
          errors={errors}
        />
      )}

      <DialogFooter>
        <Button variant="outline" onClick={onDone}>
          Cancelar
        </Button>
        <Button onClick={onCreate} disabled={!dates || available === 0 || create.isPending}>
          {create.isPending ? 'Creando…' : available > 0 ? `Crear ${available} reservas` : 'Crear reservas'}
        </Button>
      </DialogFooter>
    </div>
  )
}
