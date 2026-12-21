/** Datos compartidos entre la preparación global y las pruebas. */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

export const STATE_DIR = join(import.meta.dirname, '.state')
export const OWNER_STATE = join(STATE_DIR, 'owner.json')
export const BUSINESS_FILE = join(STATE_DIR, 'business.json')

export type Business = {
  slug: string
  name: string
  email: string
  password: string
  serviceName: string
  employeeName: string
}

export function readBusiness(): Business {
  return JSON.parse(readFileSync(BUSINESS_FILE, 'utf-8')) as Business
}
