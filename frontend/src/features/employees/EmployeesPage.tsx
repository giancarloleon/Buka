import { CalendarClock, Mail, Pencil, Phone, Plus, Trash2, UserRound } from 'lucide-react'
import { useMemo, useState } from 'react'
import { Link } from 'react-router'
import { toast } from 'sonner'
import { ConfirmDialog } from '@/components/confirm-dialog'
import { EmptyState } from '@/components/empty-state'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { useCanManage } from '@/features/auth/api'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { useMainBranch } from '@/features/branches/api'
import { useServices } from '@/features/services/api'
import { ApiError } from '@/shared/api/client'
import { type Employee, useDeleteEmployee, useEmployees } from './api'
import { EmployeeFormDialog } from './EmployeeFormDialog'
import { usePageTitle } from '@/shared/lib/use-page-title'
import { ListSkeleton } from '@/components/list-skeleton'

export function EmployeesPage() {
  usePageTitle('Empleados')
  const { data: employees, isPending, isError } = useEmployees()
  const { data: services = [] } = useServices()
  const { data: branch } = useMainBranch()
  const canManage = useCanManage()
  const deleteEmployee = useDeleteEmployee()
  const [editing, setEditing] = useState<Employee | null>(null)
  const [formOpen, setFormOpen] = useState(false)
  const [toDelete, setToDelete] = useState<Employee | null>(null)

  const serviceNames = useMemo(() => new Map(services.map((s) => [s.id, s.name])), [services])

  const openForm = (employee: Employee | null) => {
    setEditing(employee)
    setFormOpen(true)
  }

  const confirmDelete = async () => {
    if (!toDelete) return
    try {
      await deleteEmployee.mutateAsync(toDelete.id)
      toast.success('Empleado eliminado')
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
          <h1 className="text-2xl font-semibold tracking-tight">Empleados</h1>
          <p className="text-sm text-muted-foreground">Quién atiende y qué servicios realiza cada uno.</p>
        </div>
        {canManage && (
          <Button onClick={() => openForm(null)} disabled={!branch}>
            <Plus aria-hidden="true" />
            Nuevo empleado
          </Button>
        )}
      </div>

      {isPending && <ListSkeleton label="Cargando empleados" />}
      {isError && <FormAlert message="No se pudieron cargar los empleados." />}

      {employees?.length === 0 && (
        <EmptyState
          icon={UserRound}
          title="Aún no hay empleados"
          description="Añade a las personas de tu equipo para que tus clientes puedan elegir con quién reservar."
          action={
            canManage && (
              <Button variant="outline" onClick={() => openForm(null)} disabled={!branch}>
                Añadir empleado
              </Button>
            )
          }
        />
      )}

      {employees && employees.length > 0 && (
        <ul className="grid gap-3 sm:grid-cols-2">
          {employees.map((employee) => (
            <li key={employee.id} className="grid gap-3 rounded-xl border bg-card p-4">
              <div className="flex items-start gap-3">
                <div
                  aria-hidden="true"
                  className="grid size-10 shrink-0 place-items-center rounded-full bg-accent font-medium text-accent-foreground"
                >
                  {employee.display_name.charAt(0).toUpperCase()}
                </div>
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2">
                    <h2 className="truncate font-medium">{employee.display_name}</h2>
                    {!employee.is_active && <Badge variant="secondary">Inactivo</Badge>}
                  </div>
                  <div className="flex flex-wrap gap-x-3 text-xs text-muted-foreground">
                    {employee.email && (
                      <span className="inline-flex items-center gap-1">
                        <Mail aria-hidden="true" className="size-3.5" />
                        {employee.email}
                      </span>
                    )}
                    {employee.phone && (
                      <span className="inline-flex items-center gap-1">
                        <Phone aria-hidden="true" className="size-3.5" />
                        {employee.phone}
                      </span>
                    )}
                  </div>
                </div>
                {canManage && (
                  <div className="flex gap-1">
                    <Button
                      variant="ghost"
                      size="icon"
                      aria-label={`Editar ${employee.display_name}`}
                      onClick={() => openForm(employee)}
                    >
                      <Pencil aria-hidden="true" />
                    </Button>
                    <Button
                      variant="ghost"
                      size="icon"
                      aria-label={`Eliminar ${employee.display_name}`}
                      onClick={() => setToDelete(employee)}
                    >
                      <Trash2 aria-hidden="true" />
                    </Button>
                  </div>
                )}
              </div>
              <div className="flex flex-wrap gap-1.5">
                {employee.service_ids.length === 0 ? (
                  <span className="text-xs text-muted-foreground">Sin servicios asignados</span>
                ) : (
                  employee.service_ids.map((id) => (
                    <Badge key={id} variant="outline">
                      {serviceNames.get(id) ?? '…'}
                    </Badge>
                  ))
                )}
              </div>
              <Link
                to={`/app/employees/${employee.id}`}
                className="inline-flex items-center gap-1.5 justify-self-start text-sm font-medium text-primary hover:underline"
              >
                <CalendarClock aria-hidden="true" className="size-4" />
                Horario y bloqueos
              </Link>
            </li>
          ))}
        </ul>
      )}

      {branch && (
        <EmployeeFormDialog
          open={formOpen}
          onOpenChange={setFormOpen}
          employee={editing}
          services={services}
          branchId={branch.id}
        />
      )}
      <ConfirmDialog
        open={toDelete !== null}
        onOpenChange={(open) => !open && setToDelete(null)}
        title={`¿Eliminar a ${toDelete?.display_name ?? ''}?`}
        description="Dejará de aparecer al reservar. Si solo se ausenta un tiempo, márcalo como inactivo."
        pending={deleteEmployee.isPending}
        onConfirm={confirmDelete}
      />
    </div>
  )
}
