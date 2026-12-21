/**
 * Capturas de las pantallas principales para revisión visual (no son
 * comparaciones automáticas). Se guardan en e2e/screenshots/ y en CI se
 * publican como artefacto.
 */
import { type Page, test } from '@playwright/test'
import { OWNER_STATE, readBusiness } from './fixtures.ts'

const OUT = 'e2e/screenshots'

async function shot(page: Page, name: string) {
  await page.waitForLoadState('networkidle')
  await page.screenshot({ path: `${OUT}/${name}.png`, fullPage: true })
}

test('capturas @mobile', async ({ browser, page }, info) => {
  const device = info.project.name
  const business = readBusiness()

  for (const theme of ['light', 'dark'] as const) {
    await page.addInitScript((t) => localStorage.setItem('rp-theme', t), theme)
    await page.goto('/')
    await shot(page, `${device}-${theme}-landing`)
    await page.goto(`/b/${business.slug}`)
    await shot(page, `${device}-${theme}-public`)
  }

  const context = await browser.newContext({ storageState: OWNER_STATE, ...info.project.use })
  const panel = await context.newPage()
  for (const [path, name] of [
    ['/app', 'dashboard'],
    ['/app/agenda', 'agenda'],
    ['/app/calendar', 'calendar'],
  ] as const) {
    await panel.goto(path)
    await shot(panel, `${device}-light-${name}`)
  }
  await context.close()
})
