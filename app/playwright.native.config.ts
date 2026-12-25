import { defineConfig } from '@playwright/test';

// Chạy chính cửa sổ Tauri, không qua trình duyệt nào. Cần build trước bằng `pnpm native`.
export default defineConfig({ testDir: 'tests/native', workers: 1, reporter: 'list' });
