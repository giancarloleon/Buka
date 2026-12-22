import { Clock, Pencil, Plus, Scissors, Tags, Trash2, Trophy, Users } from 'lucide-react'
import { useState } from 'react'
import { toast } from 'sonner'
import { ConfirmDialog } from '@/components/confirm-dialog'
import { EmptyState } from '@/components/empty-state'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { useCanManage, useVocabulary } from '@/features/auth/api'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { useTenant } from '@/features/tenant/api'
import { ApiError } from '@/shared/api/client'
import { formatMoney } from '@/shared/lib/money'
import { type Service, useDeleteService, useServices } from './api'
import { RatesDialog } from './RatesDialog'
import { ServiceFormDialog } from './ServiceFormDialog'
import { usePageTitle } from '@/shared/lib/use-page-title'
import { ListSkeleton } from '@/components/list-skeleton'

export function ServicesPage() {
  const v = useVocabulary()
  usePageTitle(v.Services)
  const { data: services, isPending, isError } = useServices()
  const { data: tenant } = useTenant()
  const canManage = useCanManage()
  const deleteService = useDeleteService()
  const [editing, setEditing] = useState<Service | null>(null)
  const [formOpen, setFormOpen] = useState(false)
  const [toDelete, setToDelete] = useState<Service | null>(null)
  const [ratesFor, setRatesFor] = useState<Service | null>(null)
  const currency = tenant?.currency ?? 'USD'

  const openForm = (service: Service | null) => {
    setEditing(service)
    setFormOpen(true)
  }

  const confirmDelete = async () => {
    if (!toDelete) return
    try {
      await deleteService.mutateAsync(toDelete.id)
      toast.success(v.serviceDeleted)
    } catch (error) {
      toast.error(error instanceof ApiError ? error.message : 'No se pudo eliminar')
    } finally {
      setToDelete(null)
    }
  }

  return (
    <div className="grid gap-6">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">{v.Services}</h1>
          <p className="text-sm text-muted-foreground">Lo que ofreces, con su precio y duración.</p>
        </div>
        {canManage && (
          <Button onClick={() => openForm(null)}>
            <Plus aria-hidden="true" />
            {v.newService}
          </Button>
        )}
      </div>

      {isPending && <ListSkeleton label={`Cargando ${v.services}`} />}
      {isError && <FormAlert message={`No se pudo cargar la lista de ${v.services}.`} />}

      {services?.length === 0 && (
        <EmptyState
          icon={v.courts ? Trophy : Scissors}
          title={v.noServices}
          description={v.firstService}
          action={
            canManage && (
              <Button variant="outline" onClick={() => openForm(null)}>
                {v.createService}
              </Button>
            )
          }
        />
      )}

      {services && services.length > 0 && (
        <ul className="grid gap-3">
          {services.map((service) => (
            <li
              key={service.id}
              className="flex flex-wrap items-center gap-4 rounded-xl border bg-card p-4 sm:flex-nowrap"
            >
              <div className="min-w-0 flex-1">
                <div className="flex items-center gap-2">
                  <h2 className="truncate font-medium">{service.name}</h2>
                  {!service.is_active && <Badge variant="secondary">Inactivo</Badge>}
                </div>
                {service.description && (
                  <p className="truncate text-sm text-muted-foreground">{service.description}</p>
                )}
                <p className="mt-1 flex flex-wrap gap-x-4 gap-y-1 text-xs text-muted-foreground">
                  <span className="inline-flex items-center gap-1">
                    <Clock aria-hidden="true" className="size-3.5" />
                    {service.duration_minutes} min
                    {service.buffer_minutes > 0 && ` + ${service.buffer_minutes} limpieza`}
                  </span>
                  <span className="inline-flex items-center gap-1">
                    <Users aria-hidden="true" className="size-3.5" />
                    {v.countResources(service.employee_ids.length)}
                  </span>
                </p>
              </div>
              <span className="font-semibold tabular-nums">{formatMoney(service.price_cents, currency)}</span>
              {canManage && (
                <div className="flex gap-1">
                  <Button
                    variant="ghost"
                    size="icon"
                    aria-label={`Tarifas por franja de ${service.name}`}
                    title="Tarifas por franja"
                    onClick={() => setRatesFor(service)}
                  >
                    <Tags aria-hidden="true" />
                  </Button>
                  <Button
                    variant="ghost"
                    size="icon"
                    aria-label={`Editar ${service.name}`}
                    onClick={() => openForm(service)}
                  >
                    <Pencil aria-hidden="true" />
                  </Button>
                  <Button
                    variant="ghost"
                    size="icon"
                    aria-label={`Eliminar ${service.name}`}
                    onClick={() => setToDelete(service)}
                  >
                    <Trash2 aria-hidden="true" />
                  </Button>
                </div>
              )}
            </li>
          ))}
        </ul>
      )}

      <ServiceFormDialog open={formOpen} onOpenChange={setFormOpen} service={editing} currency={currency} />
      <RatesDialog
        service={ratesFor}
        currency={currency}
        onOpenChange={(open) => !open && setRatesFor(null)}
      />
      <ConfirmDialog
        open={toDelete !== null}
        onOpenChange={(open) => !open && setToDelete(null)}
        title={`¿Eliminar «${toDelete?.name ?? ''}»?`}
        description={`Se quitará también de las fichas de ${v.resources} que la tienen asignada. Si solo quieres dejar de ofrecerla, desactívala.`}
        pending={deleteService.isPending}
        onConfirm={confirmDelete}
      />
    </div>
  )
}
