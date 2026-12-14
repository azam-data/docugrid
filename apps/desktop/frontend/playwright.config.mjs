// End-to-end tests: the real UI bundle in Chromium, talking to the real app core
// through docugrid-harness (a loopback stand-in for the Tauri shell).
import { defineConfig, devices } from '@playwright/test';

export default defineConfig({
  testDir: './tests/e2e',
  timeout: 90_000,
  expect: { timeout: 15_000 },
  fullyParallel: false,
  workers: 1,
  retries: 0,
  reporter: [['list'], ['html', { open: 'never' }]],
  use: {
    ...devices['Desktop Chrome'],
    viewport: { width: 1400, height: 900 },
    trace: 'retain-on-failure',
    screenshot: 'only-on-failure',
    // A stuck click or pick fails on its own, with what it was waiting for.
    actionTimeout: 20_000,
  },
});
