import { ArrowLeft, Mail, Pencil, Phone } from 'lucide-react'
import { useState } from 'react'
import { Link, useParams } from 'react-router'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { type Booking, useBookings } from '@/features/bookings/api'
import { CancelBookingDialog, RescheduleDialog } from '@/features/bookings/BookingActionsDialogs'
import { BookingRow } from '@/features/bookings/BookingRow'
import { useCustomer } from './api'
import { CustomerFormDialog } from './CustomerFormDialog'
import { usePageTitle } from '@/shared/lib/use-page-title'

/** Rango amplio: el historial de un cliente puede abarcar años. */
const HISTORY_RANGE = { from: '2000-01-01T00:00:00Z', to: '2100-01-01T00:00:00Z' }

export function CustomerDetailPage() {
  const { id = '' } = useParams()
  const { data: customer, isPending, isError } = useCustomer(id)
  usePageTitle(customer?.full_name ?? 'Cliente')
  const { data: bookings } = useBookings({ ...HISTORY_RANGE, customerId: id }, Boolean(id))
  const [editing, setEditing] = useState(false)
  const [rescheduling, setRescheduling] = useState<Booking | null>(null)
  const [cancelling, setCancelling] = useState<Booking | null>(null)
  // "Ahora" fijado al abrir la página: separa próximas de pasadas sin cambiar en cada render.
  const [now] = useState(() => new Date().toISOString())

  if (isPending) return <p className="text-sm text-muted-foreground">Cargando…</p>
  if (isError || !customer) return <FormAlert message="No se encontró el cliente." />

  // Próximas primero (orden cronológico) y el historial, del más reciente al más antiguo.
  const upcoming = (bookings ?? []).filter((b) => b.starts_at >= now)
  const past = (bookings ?? []).filter((b) => b.starts_at < now).reverse()

  return (
    <div className="mx-auto grid max-w-3xl gap-6">
      <div>
        <Link
          to="/app/customers"
          className="inline-flex items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
        >
          <ArrowLeft aria-hidden="true" className="size-4" />
          Clientes
        </Link>
        <div className="mt-1 flex flex-wrap items-center justify-between gap-3">
          <h1 className="text-2xl font-semibold tracking-tight">{customer.full_name}</h1>
          <Button variant="outline" size="sm" onClick={() => setEditing(true)}>
            <Pencil aria-hidden="true" />
            Editar
          </Button>
        </div>
        <div className="mt-1 flex flex-wrap gap-x-4 text-sm text-muted-foreground">
          {customer.phone && (
            <span className="inline-flex items-center gap-1">
              <Phone aria-hidden="true" className="size-4" />
              {customer.phone}
            </span>
          )}
          {customer.email && (
            <span className="inline-flex items-center gap-1">
              <Mail aria-hidden="true" className="size-4" />
              {customer.email}
            </span>
          )}
        </div>
        {customer.notes && <p className="mt-2 text-sm">{customer.notes}</p>}
      </div>

      {[
        { title: 'Próximas reservas', items: upcoming, empty: 'No tiene reservas próximas.' },
        { title: 'Historial', items: past, empty: 'Todavía no hay reservas pasadas.' },
      ].map((section) => (
        <Card key={section.title}>
          <CardHeader>
            <CardTitle>{section.title}</CardTitle>
          </CardHeader>
          <CardContent>
            {section.items.length === 0 ? (
              <p className="text-sm text-muted-foreground">{section.empty}</p>
            ) : (
              <ul className="-mx-4 divide-y">
                {section.items.map((b) => (
                  <BookingRow
                    key={b.id}
                    booking={b}
                    showDate
                    person="employee"
                    onReschedule={setRescheduling}
                    onCancel={setCancelling}
                  />
                ))}
              </ul>
            )}
          </CardContent>
        </Card>
      ))}

      <CustomerFormDialog open={editing} onOpenChange={setEditing} customer={customer} />
      <RescheduleDialog booking={rescheduling} onClose={() => setRescheduling(null)} />
      <CancelBookingDialog booking={cancelling} onClose={() => setCancelling(null)} />
    </div>
  )
}
