import { readFileSync } from 'node:fs';
import react from '@vitejs/plugin-react';
import type { Plugin } from 'vite';
import { defineConfig } from 'vitest/config';
import { fillPage } from './src/brand/boot.ts';

// Cổng cố định: nếu bận thì phải tắt bản đang chạy, không được mở thêm bản nữa.
const bridge = process.env.S1POST_BRIDGE ?? 'http://127.0.0.1:4170';

const read = (file: string) => readFileSync(new URL(file, import.meta.url), 'utf8');

/** Tên, dấu và màn khởi động của `index.html` lấy từ `src/brand`. */
const brand: Plugin = {
  name: 'brand',
  transformIndexHtml: {
    order: 'pre',
    handler: (html) =>
      fillPage(html, read('./src/brand/mark.css') + read('./src/brand/boot.css')),
  },
};

export default defineConfig({
  plugins: [react(), brand],
  resolve: { tsconfigPaths: true },
  build: {
    target: ['safari17', 'chrome120'],
    // Mọi thứ nằm sẵn trên máy, nên chia nhỏ file không giúp mở app nhanh hơn.
    chunkSizeWarningLimit: 6000,
  },
  server: {
    host: '127.0.0.1',
    port: 4173,
    strictPort: true,
    proxy: { '/rpc': bridge, '/events': bridge, '/blob': bridge },
  },
  test: {
    environment: 'jsdom',
    include: ['src/**/*.test.{ts,tsx}'],
    setupFiles: ['tests/setup.ts'],
    restoreMocks: true,
    // Vitest thay file CSS bằng chuỗi trống, mà có chỗ cần đọc chính chữ trong đó.
    css: { include: [/\.css\?raw$/] },
  },
});
