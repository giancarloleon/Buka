import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { useBusinessHours, useSaveBusinessHours } from './api'
import { WeeklyHoursEditor } from './WeeklyHoursEditor'

export function BusinessHoursCard({ branchId, canEdit }: { branchId: string; canEdit: boolean }) {
  const { data, isPending, dataUpdatedAt } = useBusinessHours(branchId)
  const save = useSaveBusinessHours(branchId)

  return (
    <Card>
      <CardHeader>
        <CardTitle>Horario de atención</CardTitle>
        <CardDescription>
          Puedes partir el día en varios tramos (p. ej. mañana y tarde). Los días sin tramos están cerrados.
        </CardDescription>
      </CardHeader>
      <CardContent className="grid gap-4">
        {isPending || !data ? (
          <p className="text-sm text-muted-foreground">Cargando horario…</p>
        ) : (
          // Al guardar llega el horario nuevo del servidor: el editor se reinicia con él.
          <WeeklyHoursEditor
            key={dataUpdatedAt}
            idPrefix="business"
            initial={data.intervals}
            canEdit={canEdit}
            onSave={(intervals) => save.mutateAsync(intervals)}
          />
        )}
      </CardContent>
    </Card>
  )
}
