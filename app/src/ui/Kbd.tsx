import styles from './Kbd.module.css';

const mac = /Mac|iPhone|iPad/.test(navigator.platform);

const MAC_NAMES: Record<string, string> = {
  Mod: '⌘',
  Ctrl: '⌃',
  Alt: '⌥',
  Shift: '⇧',
  Enter: '↩',
  Escape: 'esc',
  Backspace: '⌫',
  Delete: '⌦',
  Up: '↑',
  Down: '↓',
  Left: '←',
  Right: '→',
};

/** `Mod+Shift+P` becomes `⇧⌘P` on macOS and `Ctrl+Shift+P` elsewhere. */
export function formatShortcut(keys: string, onMac = mac): string {
  const parts = keys.split('+').map((part) => part || '+');
  if (!onMac) return parts.map((part) => (part === 'Mod' ? 'Ctrl' : part)).join('+');
  const order = ['Ctrl', 'Alt', 'Shift', 'Mod'];
  const rank = (part: string) => (order.includes(part) ? order.indexOf(part) : order.length);
  return parts
    .toSorted((a, b) => rank(a) - rank(b))
    .map((part) => MAC_NAMES[part] ?? part.toUpperCase())
    .join('');
}

export function Kbd({ keys }: { keys: string }) {
  return <kbd className={styles.kbd}>{formatShortcut(keys)}</kbd>;
}
