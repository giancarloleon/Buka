/**
 * Crea un negocio nuevo para la ejecución (a través de la API real) y guarda la
 * sesión del propietario. Un solo registro por ejecución: respeta el límite de
 * intentos por IP del registro, igual que en producción.
 */
import { mkdirSync, writeFileSync } from 'node:fs'
import { type FullConfig, request } from '@playwright/test'
import { BUSINESS_FILE, type Business, OWNER_STATE, STATE_DIR } from './fixtures.ts'

export default async function globalSetup(config: FullConfig) {
  const baseURL = config.projects[0]?.use.baseURL ?? 'http://localhost:5173'
  const api = await request.newContext({ baseURL })
  const csrf = (await (await api.get('/api/v1/auth/csrf')).json()).csrf_token as string
  const headers = { 'X-CSRF-Token': csrf }
  const post = async (url: string, data: unknown, method: 'POST' | 'PUT' = 'POST') => {
    const res = await api.fetch(url, { method, data, headers })
    if (!res.ok()) throw new Error(`${method} ${url} → ${res.status()} ${await res.text()}`)
    return res.json()
  }

  const run = Date.now().toString(36)
  const business: Business = {
    slug: `e2e-${run}`,
    name: `Barbería E2E ${run}`,
    email: `e2e-${run}@example.com`,
    password: 'clave-e2e-segura',
    serviceName: 'Corte clásico',
    employeeName: 'Luis',
  }

  await post('/api/v1/auth/register', {
    full_name: 'Ana E2E',
    email: business.email,
    password: business.password,
    business_name: business.name,
    business_slug: business.slug,
    business_type: 'barbershop',
    timezone: 'America/Lima',
    currency: 'PEN',
  })

  // Abierto todos los días de 06:00 a 23:59: siempre hay horas libres hoy o mañana.
  const branches = await (await api.get('/api/v1/branches')).json()
  const branchId = branches[0].id as string
  await post(
    `/api/v1/branches/${branchId}/hours`,
    {
      intervals: [1, 2, 3, 4, 5, 6, 7].map((weekday) => ({ weekday, opens_at: '06:00', closes_at: '23:59' })),
    },
    'PUT',
  )
  const service = await post('/api/v1/services', {
    name: business.serviceName,
    description: 'Tijera y máquina',
    price_cents: 3500,
    duration_minutes: 30,
  })
  await post('/api/v1/employees', {
    branch_id: branchId,
    display_name: business.employeeName,
    service_ids: [service.id],
  })

  mkdirSync(STATE_DIR, { recursive: true })
  writeFileSync(BUSINESS_FILE, JSON.stringify(business, null, 2))
  await api.storageState({ path: OWNER_STATE })
  await api.dispose()
}
