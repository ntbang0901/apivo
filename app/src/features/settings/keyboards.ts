import { t } from '@/i18n';
import { contributions } from '@/shell/registry';

/** A preset keymap: only commands whose key differs from the app's own. */
export interface KeyboardSet {
  id: string;
  title: () => string;
  keys: Record<string, string>;
}

export const KEYBOARD_SETS: KeyboardSet[] = [
  { id: 's1post', title: () => t('{app} default'), keys: {} },
  {
    id: 'postman',
    title: () => t('Like Postman'),
    // The app's own keys already follow Postman for most commands.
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
    title: () => t('Like VS Code'),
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
 * The keymap as a `shortcuts` setting. Another command holding a key this set needs gives it up, so two
 * commands never share a key.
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
