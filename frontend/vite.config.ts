/// <reference types="vitest/config" />
import { fileURLToPath, URL } from 'node:url'
import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

const apiTarget = process.env.VITE_DEV_API_PROXY ?? 'http://127.0.0.1:8080'

// https://vite.dev/config/
export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: {
    alias: { '@': fileURLToPath(new URL('./src', import.meta.url)) },
  },
  server: {
    port: 5173,
    strictPort: true,
    // En desarrollo, la SPA y la API comparten origen a través del proxy:
    // las cookies de sesión funcionan igual que en producción (mismo dominio).
    proxy: {
      '/api': apiTarget,
      '/health': apiTarget,
    },
  },
  test: {
    globals: true,
    // Las pruebas E2E (e2e/) las ejecuta Playwright, no Vitest.
    include: ['src/**/*.test.{ts,tsx}'],
    environment: 'happy-dom',
    setupFiles: ['./src/test/setup.ts'],
    css: false,
  },
})
