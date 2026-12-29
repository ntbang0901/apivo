import { onMac } from '@/shell/shortcuts';

/**
 * On macOS the main key is ⌘, which the shell does not need. Elsewhere it is Ctrl, and Ctrl with a letter
 * belongs to the shell, so terminal pane actions need Shift too.
 */
export const KEYS = onMac
  ? { find: 'Mod+F', clear: 'Mod+K', copy: 'Mod+C', paste: 'Mod+V' }
  : { find: 'Mod+Shift+F', clear: 'Mod+Shift+K', copy: 'Mod+Shift+C', paste: 'Mod+Shift+V' };

/** On macOS every text field understands these keys, so turn them into keys the shell understands. */
export const LINE_KEYS: Record<string, string> = onMac
  ? { 'Mod+Left': '\x01', 'Mod+Right': '\x05', 'Mod+Backspace': '\x15' }
  : {};

const forShell = onMac ? [] : [...'ABCDEFGHIJKLMNOPQRSTUVWXYZ'].map((letter) => `Mod+${letter}`);

/** The terminal pane's keys, even when focus is in the find box. */
export const PANEL_KEYS = Object.values(KEYS).join(' ');
/** The terminal screen's keys. */
export const SCREEN_KEYS = [...Object.values(KEYS), ...Object.keys(LINE_KEYS), ...forShell].join(
  ' ',
);
