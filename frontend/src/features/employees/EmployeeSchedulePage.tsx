import { ArrowLeft } from 'lucide-react'
import { Link, useParams } from 'react-router'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { useCanManage, useIsOwnEmployee, useVocabulary } from '@/features/auth/api'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { AvailabilityPreviewCard } from '@/features/availability/AvailabilityPreviewCard'
import { TimeBlocksCard } from '@/features/availability/TimeBlocksCard'
import { useMainBranch } from '@/features/branches/api'
import { WeeklyHoursEditor } from '@/features/branches/WeeklyHoursEditor'
import { useServices } from '@/features/services/api'
import { useEmployee, useEmployeeSchedule, useSaveEmployeeSchedule } from './api'
import { usePageTitle } from '@/shared/lib/use-page-title'

/** Horario, descansos, bloqueos y disponibilidad de un empleado. */
export function EmployeeSchedulePage() {
  const { id = '' } = useParams()
  const { data: employee, isPending, isError } = useEmployee(id)
  const v = useVocabulary()
  usePageTitle(employee ? `Agenda de ${employee.display_name}` : v.Resource)
  const { data: branch, isPending: branchPending } = useMainBranch()
  const { data: services = [] } = useServices()
  // Propietario y administradores editan cualquier agenda; un empleado, la suya.
  const isOwn = useIsOwnEmployee(employee?.id)
  // En canchas, recepción gestiona los horarios y bloqueos de todas.
  const canEdit = useCanManage() || isOwn || v.courts

  // Las fechas por defecto ("hoy") dependen de la zona de la sucursal: se espera a conocerla.
  if (isPending || branchPending) return <p className="text-sm text-muted-foreground">Cargando…</p>
  if (isError || !employee || !branch) return <FormAlert message={v.resourceNotFound} />

  const timezone = branch.timezone
  const employeeServices = services.filter((s) => employee.service_ids.includes(s.id))

  return (
    <div className="mx-auto grid max-w-3xl gap-6">
      <div>
        <Link
          to="/app/employees"
          className="inline-flex items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
        >
          <ArrowLeft aria-hidden="true" className="size-4" />
          {v.Resources}
        </Link>
        <h1 className="mt-1 text-2xl font-semibold tracking-tight">{employee.display_name}</h1>
      </div>

      <ScheduleCard employeeId={employee.id} canEdit={canEdit} />
      <TimeBlocksCard
        scope={{ employeeId: employee.id }}
        timezone={timezone}
        canEdit={canEdit}
        title="Bloqueos"
        description="Vacaciones, citas o ausencias puntuales. También se muestran los cierres de todo el local."
      />
      <AvailabilityPreviewCard services={employeeServices} timezone={timezone} employeeId={employee.id} />
    </div>
  )
}

function ScheduleCard({ employeeId, canEdit }: { employeeId: string; canEdit: boolean }) {
  const { data, isPending, dataUpdatedAt } = useEmployeeSchedule(employeeId)
  const save = useSaveEmployeeSchedule(employeeId)

  return (
    <Card>
      <CardHeader>
        <CardTitle>Horario semanal</CardTitle>
        <CardDescription>
          {data?.uses_business_hours
            ? 'Ahora trabaja en el horario del local. Si defines tramos, se usará este horario (siempre dentro del horario del local).'
            : 'Los días sin tramos libra. Los huecos entre tramos son sus descansos.'}
        </CardDescription>
      </CardHeader>
      <CardContent className="grid gap-4">
        {isPending || !data ? (
          <p className="text-sm text-muted-foreground">Cargando horario…</p>
        ) : (
          <>
            <WeeklyHoursEditor
              key={dataUpdatedAt}
              idPrefix={`employee-${employeeId}`}
              initial={data.intervals}
              canEdit={canEdit}
              closedLabel={data.uses_business_hours ? 'Horario del local' : 'Libra'}
              onSave={(intervals) => save.mutateAsync(intervals)}
            />
            {canEdit && !data.uses_business_hours && (
              <button
                type="button"
                className="justify-self-start text-sm text-primary hover:underline"
                onClick={() => save.mutate([])}
              >
                Volver al horario del local
              </button>
            )}
          </>
        )}
      </CardContent>
    </Card>
  )
}
