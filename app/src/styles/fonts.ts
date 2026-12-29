/**
 * The file is in the app so it arrives almost at once. If it fails, draw with the system font rather than
 * hold the app.
 */
const PATIENCE = 400;

const NEEDED = [
  "400 13px 'Inter Variable'",
  "600 13px 'Inter Variable'",
  "400 12px 'IBM Plex Mono'",
];

/**
 * Waits for fonts before the first paint. A font arriving after painting changes every line's width at once,
 * and the editor and terminal measure wrong sizes. Each font has a separate file for accented letters, so the
 * sample text needs both.
 */
export async function fontsReady(): Promise<void> {
  const loading = Promise.all(NEEDED.map((font) => document.fonts.load(font, 'a\u1ea1')));
  const enough = new Promise((done) => setTimeout(done, PATIENCE));
  await Promise.race([loading.catch(() => {}), enough]);
}
