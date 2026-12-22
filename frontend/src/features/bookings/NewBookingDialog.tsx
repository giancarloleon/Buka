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
import { Textarea } from '@/components/ui/textarea'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { useMe, useVocabulary } from '@/features/auth/api'
import { PlanLimitLink } from '@/features/billing/PlanLimitLink'
import { useCustomers } from '@/features/customers/api'
import { useEmployees } from '@/features/employees/api'
import { useServices } from '@/features/services/api'
import { useTenant } from '@/features/tenant/api'
import { ApiError } from '@/shared/api/client'
import { useCreateBooking } from './api'
import { SlotPicker } from './SlotPicker'

type Props = { open: boolean; onOpenChange: (open: boolean) => void; date: string }

export function NewBookingDialog({ open, onOpenChange, date }: Props) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[92svh] overflow-y-auto sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Nueva reserva</DialogTitle>
          <DialogDescription>Para clientes que llaman o vienen al local.</DialogDescription>
        </DialogHeader>
        {open && <NewBookingForm initialDate={date} onDone={() => onOpenChange(false)} />}
      </DialogContent>
    </Dialog>
  )
}

function NewBookingForm({ initialDate, onDone }: { initialDate: string; onDone: () => void }) {
  const { data: services = [] } = useServices()
  const { data: employees = [] } = useEmployees()
  const create = useCreateBooking()
  const { data: me } = useMe()
  // Un empleado solo reserva en su propia agenda: no elige empleado (el backend lo impone igualmente).
  const ownEmployeeId = me?.tenant?.role === 'employee' ? (me.tenant.employee_id ?? undefined) : undefined
  const bookable = services.filter((s) => s.is_active && s.employee_ids.length > 0)

  const [serviceId, setServiceId] = useState(bookable[0]?.id ?? '')
  const [employeeId, setEmployeeId] = useState(ownEmployeeId ?? '')
  const [date, setDate] = useState(initialDate)
  const [time, setTime] = useState('')
  const [customerMode, setCustomerMode] = useState<'existing' | 'new'>('existing')
  const [search, setSearch] = useState('')
  const [customerId, setCustomerId] = useState('')
  const [newCustomer, setNewCustomer] = useState({ full_name: '', phone: '', email: '' })
  const [notes, setNotes] = useState('')
  const [errors, setErrors] = useState<Record<string, string>>({})
  const [formError, setFormError] = useState<string | null>(null)
  const [submitError, setSubmitError] = useState<unknown>(null)
  const { data: customers = [] } = useCustomers(search)

  const v = useVocabulary()
  const { data: tenant } = useTenant()
  const selectedService = services.find((s) => s.id === (serviceId || bookable[0]?.id))
  const eligibleEmployees = employees.filter(
    (e) => e.is_active && selectedService?.employee_ids.includes(e.id),
  )

  const onSubmit = async (e: React.FormEvent) => {
    e.preventDefault()
    const errs: Record<string, string> = {}
    if (!selectedService) errs.service_id = v.chooseService
    if (!time) errs.starts_at = 'Elige una hora'
    if (customerMode === 'existing' && !customerId) errs.customer_id = 'Elige un cliente o crea uno nuevo'
    if (customerMode === 'new' && !newCustomer.full_name.trim())
      errs['customer.full_name'] = 'Indica el nombre'
    setErrors(errs)
    setFormError(null)
    if (Object.keys(errs).length > 0 || !selectedService) return

    try {
      await create.mutateAsync({
        service_id: selectedService.id,
        ...(employeeId ? { employee_id: employeeId } : {}),
        starts_at: `${date}T${time}`,
        ...(notes.trim() ? { notes } : {}),
        ...(customerMode === 'existing' ? { customer_id: customerId } : { customer: newCustomer }),
      })
      toast.success('Reserva creada')
      onDone()
    } catch (error) {
      setSubmitError(error)
      if (error instanceof ApiError && error.fields.length > 0) {
        setErrors(Object.fromEntries(error.fields.map((f) => [f.field, f.message])))
        setFormError(error.status === 409 ? error.message : null)
      } else {
        setFormError(error instanceof ApiError ? error.message : 'No se pudo crear la reserva')
      }
    }
  }

  if (bookable.length === 0) {
    return (
      <FormAlert
        message={`Para reservar necesitas al menos una ficha activa en ${v.Services} asignada a alguna de ${v.Resources}.`}
      />
    )
  }

  return (
    <form onSubmit={onSubmit} noValidate className="grid gap-4">
      <FormAlert message={formError}>
        <PlanLimitLink error={submitError} />
      </FormAlert>
      <div className="grid gap-4 sm:grid-cols-2">
        <FormField label={v.Service} error={errors.service_id}>
          <NativeSelect
            value={selectedService?.id}
            onChange={(e) => {
              setServiceId(e.target.value)
              setEmployeeId('')
              setTime('')
            }}
          >
            {bookable.map((s) => (
              <option key={s.id} value={s.id}>
                {s.name} ({s.duration_minutes} min)
              </option>
            ))}
          </NativeSelect>
        </FormField>
        {!ownEmployeeId && (
          <FormField label={v.Resource} error={errors.employee_id}>
            <NativeSelect value={employeeId} onChange={(e) => setEmployeeId(e.target.value)}>
              <option value="">{v.anyResource}</option>
              {eligibleEmployees.map((emp) => (
                <option key={emp.id} value={emp.id}>
                  {emp.display_name}
                </option>
              ))}
            </NativeSelect>
          </FormField>
        )}
      </div>
      <FormField label="Día">
        <Input
          type="date"
          value={date}
          onChange={(e) => {
            setDate(e.target.value)
            setTime('')
          }}
        />
      </FormField>
      <SlotPicker
        idPrefix="new-booking"
        serviceId={selectedService?.id}
        date={date}
        employeeId={employeeId || undefined}
        value={time}
        onChange={setTime}
        priceCurrency={tenant?.currency}
      />
      {errors.starts_at && <p className="-mt-2 text-xs font-medium text-destructive">{errors.starts_at}</p>}

      <fieldset className="grid gap-3">
        <legend className="mb-1 text-sm font-medium">Cliente</legend>
        <div role="radiogroup" aria-label="Tipo de cliente" className="flex gap-2">
          {(['existing', 'new'] as const).map((mode) => (
            <Button
              key={mode}
              type="button"
              size="sm"
              role="radio"
              aria-checked={customerMode === mode}
              variant={customerMode === mode ? 'default' : 'outline'}
              onClick={() => setCustomerMode(mode)}
            >
              {mode === 'existing' ? 'Cliente existente' : 'Nuevo cliente'}
            </Button>
          ))}
        </div>
        {customerMode === 'existing' ? (
          <div className="grid gap-2">
            <FormField label="Buscar cliente" error={errors.customer_id}>
              <Input
                type="search"
                placeholder="Nombre, email o teléfono"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
              />
            </FormField>
            <ul aria-label="Resultados" className="grid max-h-40 gap-1 overflow-y-auto">
              {customers.slice(0, 8).map((c) => (
                <li key={c.id}>
                  <button
                    type="button"
                    aria-pressed={customerId === c.id}
                    onClick={() => setCustomerId(c.id)}
                    className={
                      customerId === c.id
                        ? 'w-full rounded-md border border-primary bg-accent px-3 py-1.5 text-left text-sm'
                        : 'w-full rounded-md border px-3 py-1.5 text-left text-sm hover:bg-accent'
                    }
                  >
                    <span className="font-medium">{c.full_name}</span>
                    {c.phone && <span className="text-muted-foreground"> · {c.phone}</span>}
                  </button>
                </li>
              ))}
              {customers.length === 0 && (
                <li className="text-sm text-muted-foreground">Sin resultados. Crea un cliente nuevo.</li>
              )}
            </ul>
          </div>
        ) : (
          <div className="grid gap-3 sm:grid-cols-2">
            <div className="sm:col-span-2">
              <FormField label="Nombre del cliente" error={errors['customer.full_name']}>
                <Input
                  value={newCustomer.full_name}
                  onChange={(e) => setNewCustomer({ ...newCustomer, full_name: e.target.value })}
                />
              </FormField>
            </div>
            <FormField label="Teléfono" error={errors['customer.phone']}>
              <Input
                type="tel"
                value={newCustomer.phone}
                onChange={(e) => setNewCustomer({ ...newCustomer, phone: e.target.value })}
              />
            </FormField>
            <FormField label="Email" error={errors['customer.email']}>
              <Input
                type="email"
                value={newCustomer.email}
                onChange={(e) => setNewCustomer({ ...newCustomer, email: e.target.value })}
              />
            </FormField>
          </div>
        )}
      </fieldset>

      <FormField label="Notas (opcional)">
        <Textarea rows={2} value={notes} onChange={(e) => setNotes(e.target.value)} />
      </FormField>
      <DialogFooter>
        <Button type="button" variant="outline" onClick={onDone}>
          Cancelar
        </Button>
        <Button type="submit" disabled={create.isPending}>
          {create.isPending ? 'Reservando…' : 'Reservar'}
        </Button>
      </DialogFooter>
    </form>
  )
}
