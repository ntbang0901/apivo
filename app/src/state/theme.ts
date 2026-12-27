import { useSyncExternalStore } from 'react';
import { platform } from '@/platform';
import { wearTheme } from '@/styles/look';
import { type ThemeKind, type ThemeSettings, themeById, themeFor, themeOr } from '@/styles/themes';

/** `public/theme-boot.js` đọc khóa này trước khi vẽ trang. */
const BOOT = 's1post.theme';
const DARK = '(prefers-color-scheme: dark)';

export const systemKind = (): ThemeKind => (window.matchMedia?.(DARK).matches ? 'dark' : 'light');

let chosen: ThemeSettings | null = null;
let preview: string | null = null;

export function applyTheme(settings: ThemeSettings): void {
  chosen = settings;
  // Khung cửa sổ, hộp chọn file và menu của hệ điều hành đi theo. Theo máy thì phải thả cho máy lo,
  // nếu không `prefers-color-scheme` trả lời theo cửa sổ chứ không theo máy nữa.
  platform.setTheme(settings.theme === 'system' ? 'system' : themeFor(settings, 'light').kind);
  keepForBoot(settings);
  // Chọn đúng theme đang xem thử là xem xong, nếu không máy hay cửa sổ khác đổi thì app đứng yên.
  if (themeFor(settings, systemKind()).id === preview) preview = null;
  paint();
}

/** Mặc thử một theme mà không đổi cài đặt. `null` là về theme đang chọn. */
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
    // Không ghi được thì lần mở sau chỉ lóe theme mặc định một nhịp.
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

/** Sáng hay tối của máy, vẽ lại khi máy đổi. */
export const useSystemKind = (): ThemeKind => useSyncExternalStore(follow, systemKind);
