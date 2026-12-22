import { Gauge } from 'lucide-react'
import { Link } from 'react-router'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'

/** Sección de analítica en una empresa Free: qué ofrece y enlace a los planes. */
export function ProOnlyCard({ title, description }: { title: string; description: string }) {
  return (
    <Card>
      <CardHeader>
        <CardTitle>{title}</CardTitle>
        <CardDescription>{description}</CardDescription>
      </CardHeader>
      <CardContent className="flex flex-wrap items-center gap-3 text-sm">
        <Gauge aria-hidden="true" className="size-4 text-muted-foreground" />
        <span>Disponible en el plan Pro.</span>
        <Link to="/app/billing" className="font-medium text-primary underline-offset-4 hover:underline">
          Ver planes
        </Link>
      </CardContent>
    </Card>
  )
}
