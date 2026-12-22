import { ChevronDown, MapPin, MessageCircle, Phone } from 'lucide-react'
import { useState } from 'react'
import { cn } from 'cn'
import type { PublicProfile } from './api'
import { mapsLink, statusLabel, todayStatus, weekSchedule, whatsappLink } from './opening'

const typeLabels: Record<PublicProfile['business']['business_type'], string> = {
  barbershop: 'Barbería',
  hair_salon: 'Peluquería',
}

function initials(name: string): string {
  return (
    name
      .split(/\s+/)
      .filter(Boolean)
      .slice(0, 2)
      .map((w) => w.charAt(0).toUpperCase())
      .join('') || '·'
  )
}

const linkClass =
  'inline-flex items-center gap-1.5 rounded-full border bg-background px-3 py-1.5 text-sm font-medium hover:bg-accent focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:outline-none'

/** Cabecera de la página pública: quién es, si está abierto y cómo contactar o llegar. */
export function BusinessHeader({ profile }: { profile: PublicProfile }) {
  const { business, opening_hours: hours } = profile
  // Hora de la carga de la página: basta para «Abierto ahora».
  const [now] = useState(() => new Date())
  const status = hours.length > 0 ? todayStatus(hours, business.timezone, now) : null
  const whatsapp = business.phone ? whatsappLink(business.phone) : null

  return (
    <div className="grid gap-3">
      <div className="flex items-center gap-3">
        <span
          aria-hidden="true"
          className="grid size-12 shrink-0 place-items-center rounded-full bg-primary/10 text-lg font-semibold text-primary"
        >
          {initials(business.name)}
        </span>
        <div className="min-w-0">
          <h1 className="text-xl font-semibold tracking-tight">{business.name}</h1>
          <p className="text-sm text-muted-foreground">
            {typeLabels[business.business_type]}
            {status && (
              <>
                {' · '}
                <span className={cn(status.kind === 'open' ? 'font-medium text-success' : '')}>
                  {statusLabel(status)}
                </span>
              </>
            )}
          </p>
        </div>
      </div>

      {(business.address || business.phone) && (
        <div className="flex flex-wrap gap-2">
          {business.address && (
            <a
              href={mapsLink(business.address)}
              target="_blank"
              rel="noopener noreferrer"
              className={linkClass}
            >
              <MapPin aria-hidden="true" className="size-4" />
              <span className="max-w-56 truncate">{business.address}</span>
              <span className="sr-only">(abre Google Maps)</span>
            </a>
          )}
          {business.phone && (
            <a href={`tel:${business.phone.replace(/[^\d+]/g, '')}`} className={linkClass}>
              <Phone aria-hidden="true" className="size-4" />
              Llamar
              <span className="sr-only">al {business.phone}</span>
            </a>
          )}
          {whatsapp && (
            <a href={whatsapp} target="_blank" rel="noopener noreferrer" className={linkClass}>
              <MessageCircle aria-hidden="true" className="size-4" />
              WhatsApp
            </a>
          )}
        </div>
      )}

      {hours.length > 0 && (
        <details className="group text-sm">
          <summary className="inline-flex cursor-pointer list-none items-center gap-1 text-muted-foreground hover:text-foreground">
            Ver horario
            <ChevronDown aria-hidden="true" className="size-4 transition-transform group-open:rotate-180" />
          </summary>
          <dl className="mt-2 grid max-w-xs grid-cols-[auto_1fr] gap-x-4 gap-y-1">
            {weekSchedule(hours).map((d) => (
              <div key={d.weekday} className="contents">
                <dt className="capitalize text-muted-foreground">{d.day}</dt>
                <dd className="tabular-nums">{d.text}</dd>
              </div>
            ))}
          </dl>
        </details>
      )}
    </div>
  )
}
