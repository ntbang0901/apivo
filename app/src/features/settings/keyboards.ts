import { t } from '@/i18n';
import { contributions } from '@/shell/registry';

/** Một bộ phím sẵn: chỉ ghi những lệnh có phím khác với phím gốc của app. */
export interface KeyboardSet {
  id: string;
  title: () => string;
  keys: Record<string, string>;
}

export const KEYBOARD_SETS: KeyboardSet[] = [
  { id: 's1post', title: () => t('Mặc định của {app}'), keys: {} },
  {
    id: 'postman',
    title: () => t('Giống Postman'),
    // Phím gốc của app vốn đã theo Postman ở hầu hết các lệnh.
    keys: {
      'request.sendAndSave': 'Mod+Alt+Enter',
      'view.toRequest': 'Mod+Alt+Up',
      'view.toResponse': 'Mod+Alt+Down',
      'tab.back': 'Mod+[',
      'tab.forward': 'Mod+]',
      'console.clear': 'Mod+Shift+K',
    },
  },
  {
    id: 'vscode',
    title: () => t('Giống VS Code'),
    keys: {
      'app.search': 'Mod+P',
      'request.new': 'Mod+N',
      'request.format': 'Alt+Shift+F',
      'view.sidebar': 'Mod+B',
      'view.sidePanel': 'Mod+Alt+B',
      'view.console': 'Mod+Shift+Y',
      'view.revealInTree': 'Mod+Shift+E',
      'example.save': 'Mod+Alt+E',
      'tab.splitRight': 'Mod+\\',
      'tab.next': 'Mod+Alt+Right',
      'tab.previous': 'Mod+Alt+Left',
      'tab.back': 'Ctrl+-',
      'tab.forward': 'Ctrl+Shift+-',
    },
  },
];

/**
 * Bộ phím ở dạng cài đặt `shortcuts`. Lệnh khác đang có phím mà bộ này cần thì nhường phím đó, nên
 * không bao giờ có hai lệnh cùng một phím.
 */
export function shortcutsIn({ keys }: KeyboardSet): Record<string, string> {
  const taken = new Set(Object.values(keys));
  return Object.fromEntries(
    contributions('commands').flatMap(({ id, shortcut = '' }) => {
      const wanted = keys[id] ?? (taken.has(shortcut) ? '' : shortcut);
      return wanted === shortcut ? [] : [[id, wanted]];
    }),
  );
}
