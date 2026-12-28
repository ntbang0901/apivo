import { defineConfig } from '@playwright/test';

// Drives the real Tauri window, with no browser. Run it with `pnpm native`, which builds the window first.
export default defineConfig({ testDir: 'tests/native', workers: 1, reporter: 'list' });
