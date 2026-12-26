import { onMac } from '@/shell/shortcuts';

/**
 * Trên macOS phím chính là ⌘ nên shell không cần tới. Nơi khác nó là Ctrl, mà Ctrl kèm một chữ cái
 * là phím của shell, nên việc của khung terminal phải thêm Shift.
 */
export const KEYS = onMac
  ? { find: 'Mod+F', clear: 'Mod+K', copy: 'Mod+C', paste: 'Mod+V' }
  : { find: 'Mod+Shift+F', clear: 'Mod+Shift+K', copy: 'Mod+Shift+C', paste: 'Mod+Shift+V' };

/** Trên macOS mọi ô chữ đều hiểu những phím này, nên đổi chúng thành phím mà shell hiểu. */
export const LINE_KEYS: Record<string, string> = onMac
  ? { 'Mod+Left': '\x01', 'Mod+Right': '\x05', 'Mod+Backspace': '\x15' }
  : {};

const forShell = onMac ? [] : [...'ABCDEFGHIJKLMNOPQRSTUVWXYZ'].map((letter) => `Mod+${letter}`);

/** Phím của khung terminal, kể cả khi con trỏ ở ô tìm. */
export const PANEL_KEYS = Object.values(KEYS).join(' ');
/** Phím của màn hình terminal. */
export const SCREEN_KEYS = [...Object.values(KEYS), ...Object.keys(LINE_KEYS), ...forShell].join(
  ' ',
);
