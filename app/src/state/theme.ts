import { useSyncExternalStore } from 'react';
import { platform } from '@/platform';
import { wearTheme } from '@/styles/look';
import { type ThemeKind, type ThemeSettings, themeById, themeFor, themeOr } from '@/styles/themes';

/** `public/theme-boot.js` reads this key before the page draws. */
const BOOT = 's1post.theme';
const DARK = '(prefers-color-scheme: dark)';

export const systemKind = (): ThemeKind => (window.matchMedia?.(DARK).matches ? 'dark' : 'light');

let chosen: ThemeSettings | null = null;
let preview: string | null = null;

export function applyTheme(settings: ThemeSettings): void {
  chosen = settings;
  // The window frame, file pickers and menus of the system follow. Following the machine it has to be left to
  // the machine, or `prefers-color-scheme` answers for the window instead of the machine.
  platform.setTheme(settings.theme === 'system' ? 'system' : themeFor(settings, 'light').kind);
  keepForBoot(settings);
  // Choosing the previewed theme ends the preview, or the app would stay put when the machine or another
  // window changes.
  if (themeFor(settings, systemKind()).id === preview) preview = null;
  paint();
}

/** Wears a theme without changing settings. `null` returns to the chosen one. */
export function previewTheme(id: string | null): void {
  if (preview === id) return;
  preview = id;
  paint();
}

function paint(): void {
  const tried = preview === null ? undefined : themeById(preview);
  if (tried) wearTheme(tried, true);
  else if (chosen) wearTheme(themeFor(chosen, systemKind()));
}

function keepForBoot(settings: ThemeSettings): void {
  const worn =
    settings.theme === 'system'
      ? {
          day: themeOr(settings.dayTheme, 'light').id,
          night: themeOr(settings.nightTheme, 'dark').id,
        }
      : { fixed: themeFor(settings, 'light').id };
  try {
    localStorage.setItem(BOOT, JSON.stringify(worn));
  } catch {
    // If it cannot be written the next launch only flashes the default theme briefly.
  }
}

const follow = (changed: () => void) => {
  const query = window.matchMedia?.(DARK);
  query?.addEventListener('change', changed);
  return () => query?.removeEventListener('change', changed);
};
follow(() => {
  preview = null;
  paint();
});

/** The machine's light or dark, redrawn when the machine changes. */
export const useSystemKind = (): ThemeKind => useSyncExternalStore(follow, systemKind);
