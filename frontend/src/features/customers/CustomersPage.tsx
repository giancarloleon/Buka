import { Plus, Search, UsersRound } from 'lucide-react'
import { useState } from 'react'
import { Link } from 'react-router'
import { EmptyState } from '@/components/empty-state'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { useCustomers } from './api'
import { CustomerFormDialog } from './CustomerFormDialog'
import { usePageTitle } from '@/shared/lib/use-page-title'
import { ListSkeleton } from '@/components/list-skeleton'

export function CustomersPage() {
  usePageTitle('Clientes')
  const [search, setSearch] = useState('')
  const [creating, setCreating] = useState(false)
  const { data: customers, isPending, isError } = useCustomers(search)

  return (
    <div className="grid gap-6">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">Clientes</h1>
          <p className="text-sm text-muted-foreground">Datos de contacto e historial de reservas.</p>
        </div>
        <Button onClick={() => setCreating(true)}>
          <Plus aria-hidden="true" />
          Nuevo cliente
        </Button>
      </div>

      <div className="relative max-w-sm">
        <Search aria-hidden="true" className="absolute top-2.5 left-3 size-4 text-muted-foreground" />
        <Input
          type="search"
          aria-label="Buscar clientes"
          placeholder="Buscar por nombre, email o teléfono"
          className="pl-9"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
        />
      </div>

      {isPending && <ListSkeleton label="Cargando clientes" />}
      {isError && <FormAlert message="No se pudieron cargar los clientes." />}
      {customers?.length === 0 && (
        <EmptyState
          icon={UsersRound}
          title={search ? 'Sin resultados' : 'Aún no hay clientes'}
          description={
            search
              ? 'Prueba con otro nombre, email o teléfono.'
              : 'Los clientes se crean al hacer una reserva o desde aquí.'
          }
        />
      )}
      {customers && customers.length > 0 && (
        <ul className="divide-y rounded-xl border bg-card">
          {customers.map((c) => (
            <li key={c.id}>
              <Link
                to={`/app/customers/${c.id}`}
                className="flex flex-wrap items-center gap-x-4 gap-y-1 px-4 py-3 hover:bg-accent/50"
              >
                <span className="min-w-0 flex-1 truncate font-medium">{c.full_name}</span>
                <span className="text-sm text-muted-foreground">{c.phone ?? c.email ?? 'Sin contacto'}</span>
                <span className="w-28 text-right text-sm text-muted-foreground">
                  {c.bookings_count === 1 ? '1 reserva' : `${c.bookings_count} reservas`}
                </span>
              </Link>
            </li>
          ))}
        </ul>
      )}

      <CustomerFormDialog open={creating} onOpenChange={setCreating} customer={null} />
    </div>
  )
}
