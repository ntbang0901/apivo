import { defineConfig, devices } from '@playwright/test';

// The app runs in WebKit on macOS and Linux, so the tests use WebKit. They do not cover WebView2 on Windows.
export default defineConfig({
  testDir: 'tests/e2e',
  fullyParallel: true,
  workers: 4,
  reporter: 'list',
  expect: { timeout: 5000 },
  use: {
    ...devices['Desktop Safari'],
    viewport: { width: 1440, height: 900 },
    deviceScaleFactor: 1,
    // The app follows the language of the machine by default, and these tests read Vietnamese text.
    locale: 'vi-VN',
    // Screenshots in a trace make WebKit capture its window many times a second for the whole run, and
    // on macOS that has crashed WindowServer and logged the user out.
    trace: { mode: 'retain-on-failure', screenshots: false },
  },
});
