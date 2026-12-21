import { cn } from 'cn'
import { type BookingStatus, statusLabels } from './api'

const styles: Record<BookingStatus, string> = {
  pending: 'border-warning/40 bg-warning/15 text-foreground',
  confirmed: 'border-primary/30 bg-primary/10 text-primary',
  completed: 'border-success/30 bg-success/15 text-foreground',
  cancelled: 'border-border bg-muted text-muted-foreground line-through',
  no_show: 'border-destructive/30 bg-destructive/10 text-destructive',
}

export function StatusBadge({ status }: { status: BookingStatus }) {
  return (
    <span
      className={cn(
        'inline-flex items-center rounded-md border px-2 py-0.5 text-xs font-medium',
        styles[status],
      )}
    >
      {statusLabels[status]}
    </span>
  )
}
