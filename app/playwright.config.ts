import { defineConfig, devices } from '@playwright/test';

// App chạy trong WebKit của macOS, nên chỉ cần thử trên WebKit.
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
    // Ngôn ngữ của app mặc định theo máy, mà các test đọc chữ tiếng Việt.
    locale: 'vi-VN',
    // Screenshots in a trace make WebKit capture its window many times a second for the whole run, and
    // on macOS that has crashed WindowServer and logged the user out.
    trace: { mode: 'retain-on-failure', screenshots: false },
  },
});
