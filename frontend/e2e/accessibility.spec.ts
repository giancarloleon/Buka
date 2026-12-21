/**
 * Análisis automático de accesibilidad (axe) en las pantallas principales, en
 * tema claro y oscuro. Falla si hay infracciones graves o críticas.
 * axe no sustituye a probar con un lector de pantalla, pero detecta lo común:
 * contraste, etiquetas, roles, nombres accesibles.
 */
import AxeBuilder from '@axe-core/playwright'
import { type Page, expect, test } from '@playwright/test'
import { OWNER_STATE, readBusiness } from './fixtures.ts'

async function expectNoSeriousViolations(page: Page) {
  const results = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21aa']).analyze()
  const serious = results.violations.filter((v) => v.impact === 'serious' || v.impact === 'critical')
  const summary = serious.map(
    (v) => `${v.id}: ${v.help} (${v.nodes.map((n) => n.target.join(' ')).join(', ')})`,
  )
  expect(summary).toEqual([])
}

for (const theme of ['light', 'dark'] as const) {
  test.describe(`tema ${theme}`, () => {
    test.beforeEach(async ({ page }) => {
      await page.addInitScript((t) => localStorage.setItem('rp-theme', t), theme)
    })

    test('páginas públicas', async ({ page }) => {
      const business = readBusiness()
      for (const path of ['/', '/login', '/register', `/b/${business.slug}`]) {
        await page.goto(path)
        await page.waitForLoadState('networkidle')
        await expectNoSeriousViolations(page)
      }
    })

    test('panel', async ({ browser }) => {
      const context = await browser.newContext({ storageState: OWNER_STATE })
      const page = await context.newPage()
      await page.addInitScript((t) => localStorage.setItem('rp-theme', t), theme)
      for (const path of ['/app', '/app/agenda', '/app/calendar', '/app/services', '/app/settings']) {
        await page.goto(path)
        await page.waitForLoadState('networkidle')
        await expectNoSeriousViolations(page)
      }
      await context.close()
    })
  })
}
