import { defineConfig, devices } from '@playwright/test'

/**
 * Pruebas de extremo a extremo: navegador real contra la API y el frontend de verdad.
 * En local reutilizan los servidores ya arrancados; en CI los arranca Playwright.
 */
const API_ENV = {
  APP_ENV: 'test',
  APP_HOST: '127.0.0.1',
  APP_PORT: '8080',
  DATABASE_URL: process.env.DATABASE_URL ?? 'postgres://reservapro:reservapro_dev@127.0.0.1:5432/reservapro',
  CORS_ALLOWED_ORIGINS: 'http://localhost:5173',
  APP_PUBLIC_URL: 'http://localhost:5173',
  COOKIE_SECURE: 'false',
  RUST_LOG: 'api=warn',
}

export default defineConfig({
  testDir: './e2e',
  globalSetup: './e2e/global-setup.ts',
  fullyParallel: false,
  workers: 1,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? [['list'], ['html', { open: 'never' }]] : 'list',
  use: {
    baseURL: 'http://localhost:5173',
    locale: 'es-PE',
    timezoneId: 'America/Lima',
    trace: 'retain-on-failure',
    screenshot: 'only-on-failure',
  },
  projects: [
    { name: 'desktop', use: { ...devices['Desktop Chrome'] } },
    { name: 'mobile', use: { ...devices['Pixel 7'] }, grep: /@mobile/ },
  ],
  webServer: [
    {
      command: 'cargo run --quiet',
      cwd: '../backend',
      url: 'http://127.0.0.1:8080/health/ready',
      env: API_ENV,
      reuseExistingServer: !process.env.CI,
      timeout: 600_000,
    },
    {
      command: 'pnpm dev',
      url: 'http://localhost:5173',
      reuseExistingServer: !process.env.CI,
      timeout: 120_000,
    },
  ],
})
