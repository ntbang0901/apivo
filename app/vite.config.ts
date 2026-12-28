import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import react from '@vitejs/plugin-react';
import type { Plugin } from 'vite';
import { defineConfig } from 'vitest/config';
import { fillPage } from './src/brand/boot.ts';
import { themeCss } from './src/styles/themeCss.ts';

const bridge = process.env.S1POST_BRIDGE ?? 'http://127.0.0.1:4170';

const read = (file: string) => readFileSync(new URL(file, import.meta.url), 'utf8');

/** The name, logo and boot screen of `index.html` come from `src/brand`. */
const brand: Plugin = {
  name: 'brand',
  transformIndexHtml: {
    order: 'pre',
    handler: (html) => fillPage(html, read('./src/brand/mark.css') + read('./src/brand/boot.css')),
  },
};

/** `virtual:themes.css`: CSS variables generated from the theme JSON files. */
function themes(): Plugin {
  const folder = join(import.meta.dirname, 'src/styles/themes');
  const id = 'virtual:themes.css';
  return {
    name: 's1post-themes',
    resolveId: (source) => (source === id ? `\0${id}` : null),
    load(source) {
      if (source !== `\0${id}`) return null;
      const list = readdirSync(folder)
        .filter((file) => file.endsWith('.json'))
        .map((file) => {
          const path = join(folder, file);
          this.addWatchFile(path);
          return JSON.parse(readFileSync(path, 'utf8'));
        })
        .toSorted((a, b) => a.order - b.order);
      return themeCss(list);
    },
  };
}

export default defineConfig({
  plugins: [themes(), react(), brand],
  resolve: { tsconfigPaths: true },
  build: {
    target: ['safari17', 'chrome120'],
    // Everything is already on disk, so splitting the bundle would not open the app any faster.
    chunkSizeWarningLimit: 6000,
  },
  server: {
    host: '127.0.0.1',
    port: 4173,
    // A busy port means a dev server is already running: stop it instead of starting a second one.
    strictPort: true,
    proxy: { '/rpc': bridge, '/events': bridge, '/blob': bridge },
  },
  test: {
    environment: 'jsdom',
    include: ['src/**/*.test.{ts,tsx}'],
    setupFiles: ['tests/setup.ts'],
    restoreMocks: true,
    // Vitest replaces CSS files with an empty string, but some tests read their text.
    css: { include: [/\.css\?raw$/] },
  },
});
