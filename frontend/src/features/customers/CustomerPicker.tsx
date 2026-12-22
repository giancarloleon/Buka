import { FormField } from '@/components/form-field'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import type { Customer } from './api'

export type NewCustomer = { full_name: string; phone: string; email: string }

type Props = {
  mode: 'existing' | 'new'
  onMode: (mode: 'existing' | 'new') => void
  search: string
  onSearch: (q: string) => void
  customers: Customer[]
  customerId: string
  onCustomerId: (id: string) => void
  newCustomer: NewCustomer
  onNewCustomer: (c: NewCustomer) => void
  /** Errores por campo: `customer_id`, `customer.full_name`… */
  errors: Record<string, string>
}

/** Elegir un cliente existente (buscando) o los datos de uno nuevo. */
export function CustomerPicker({
  mode: customerMode,
  onMode,
  search,
  onSearch,
  customers,
  customerId,
  onCustomerId,
  newCustomer,
  onNewCustomer,
  errors,
}: Props) {
  return (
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
            onClick={() => onMode(mode)}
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
              onChange={(e) => onSearch(e.target.value)}
            />
          </FormField>
          <ul aria-label="Resultados" className="grid max-h-40 gap-1 overflow-y-auto">
            {customers.slice(0, 8).map((c) => (
              <li key={c.id}>
                <button
                  type="button"
                  aria-pressed={customerId === c.id}
                  onClick={() => onCustomerId(c.id)}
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
                onChange={(e) => onNewCustomer({ ...newCustomer, full_name: e.target.value })}
              />
            </FormField>
          </div>
          <FormField label="Teléfono" error={errors['customer.phone']}>
            <Input
              type="tel"
              value={newCustomer.phone}
              onChange={(e) => onNewCustomer({ ...newCustomer, phone: e.target.value })}
            />
          </FormField>
          <FormField label="Email" error={errors['customer.email']}>
            <Input
              type="email"
              value={newCustomer.email}
              onChange={(e) => onNewCustomer({ ...newCustomer, email: e.target.value })}
            />
          </FormField>
        </div>
      )}
    </fieldset>
  )
}
