/**
 * Recorrido completo con navegador real: un cliente reserva en la página pública,
 * el negocio la ve en su agenda y el cliente la cambia de día y la cancela con su enlace.
 */
import { expect, test } from '@playwright/test'
import { OWNER_STATE, readBusiness } from './fixtures.ts'

test('un cliente reserva online y el negocio lo ve en su agenda @mobile', async ({ browser, page }, info) => {
  const business = readBusiness()
  // Nombre único por proyecto (escritorio / móvil): cada ejecución busca su propia reserva.
  const customer = `Cliente E2E ${info.project.name}`

  // --- Cliente (sin sesión) ---
  await page.goto(`/b/${business.slug}`)
  await expect(page.getByRole('heading', { name: business.name })).toBeVisible()
  await page.getByRole('button', { name: new RegExp(business.serviceName) }).click()
  // Un solo profesional: la página salta el paso «¿Con quién?».

  // Mañana siempre tiene horas (el negocio abre de 06:00 a 23:59).
  const days = page.getByRole('radiogroup', { name: 'Día' }).getByRole('radio')
  await days.nth(1).click()
  // Las horas van agrupadas (mañana, tarde, noche): la primera libre.
  const slot = page
    .getByRole('radiogroup', { name: /^Horas libres/ })
    .first()
    .getByRole('radio')
    .first()
  const time = (await slot.textContent())?.trim() ?? ''
  await slot.click()
  await page.getByRole('button', { name: 'Continuar' }).click()

  await page.getByLabel('Nombre y apellidos').fill(customer)
  await page.getByLabel('Teléfono').fill('+51 999 000 111')
  await page.getByRole('button', { name: 'Confirmar reserva' }).click()
  await expect(page.getByRole('heading', { name: '¡Reserva confirmada!' })).toBeVisible()
  const manageHref = await page.getByRole('link', { name: 'gestionar mi reserva' }).getAttribute('href')
  expect(manageHref).toMatch(/\/reserva\/.+\?token=/)

  // --- Negocio: la reserva aparece en la agenda de mañana ---
  const owner = await browser.newContext({ storageState: OWNER_STATE })
  const panel = await owner.newPage()
  await panel.goto('/app/agenda')
  await panel.getByRole('button', { name: 'Día siguiente' }).click()
  const row = panel.getByRole('listitem').filter({ hasText: customer })
  await expect(row).toBeVisible()
  await expect(row.getByText(new RegExp(`^${time} –`))).toBeVisible()

  // --- Cliente: la pasa a pasado mañana desde su enlace ---
  await page.goto(manageHref ?? '/')
  await page.getByRole('button', { name: 'Cambiar fecha u hora' }).click()
  await page.getByRole('radiogroup', { name: 'Día' }).getByRole('radio').nth(2).click()
  await page
    .getByRole('radiogroup', { name: /^Horas libres/ })
    .first()
    .getByRole('radio')
    .first()
    .click()
  await page.getByRole('button', { name: 'Confirmar cambio' }).click()
  await expect(page.getByText(/Listo: tu nueva cita es el/)).toBeVisible()

  // --- Cliente: la cancela ---
  await page.getByRole('button', { name: 'Cancelar reserva' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Cancelar reserva' }).click()
  await expect(page.getByText(/La reserva está cancelada/)).toBeVisible()

  // --- Negocio: la ve cancelada en su nuevo día ---
  await panel.reload()
  await panel.getByRole('button', { name: 'Día siguiente' }).click()
  await panel.getByRole('button', { name: 'Día siguiente' }).click()
  await expect(
    panel.getByRole('listitem').filter({ hasText: customer }).getByText('Cancelada', { exact: true }),
  ).toBeVisible()
  await owner.close()
})

test('el propietario crea una reserva desde la agenda y no puede duplicar la hora', async ({ browser }) => {
  const owner = await browser.newContext({ storageState: OWNER_STATE })
  const page = await owner.newPage()
  await page.goto('/app/agenda')
  await page.getByRole('button', { name: 'Día siguiente' }).click()

  const book = async (name: string) => {
    await page.getByRole('button', { name: 'Nueva reserva' }).click()
    const dialog = page.getByRole('dialog')
    await dialog.getByLabel('u otra hora').fill('07:00')
    await dialog.getByRole('radio', { name: 'Nuevo cliente' }).click()
    await dialog.getByLabel('Nombre del cliente').fill(name)
    await dialog.getByRole('button', { name: 'Reservar' }).click()
    return dialog
  }

  await book('Primero E2E')
  await expect(page.getByText('Primero E2E')).toBeVisible()

  const dialog = await book('Segundo E2E')
  await expect(dialog.getByRole('alert')).toContainText('Ese horario ya no está disponible')
  await owner.close()
})
