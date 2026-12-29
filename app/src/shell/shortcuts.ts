import { changeSettings, useSettings } from '@/state/settings';
import { isDialogOpen } from '@/ui/dialogs';
import { type Command, contributions, isUsable } from './registry';

const NAMES: Record<string, string> = {
  ' ': 'Space',
  ArrowUp: 'Up',
  ArrowDown: 'Down',
  ArrowLeft: 'Left',
  ArrowRight: 'Right',
};

export const onMac = /Mac|iPhone|iPad/.test(navigator.platform);

type Pressed = Pick<KeyboardEvent, 'key' | 'code' | 'metaKey' | 'ctrlKey' | 'altKey' | 'shiftKey'>;

/** The key combination just pressed like `Mod+Shift+P`, or `null` when only modifiers are pressed. */
export function pressedKeys(event: Pressed, isMac = onMac): string | null {
  const name = keyName(event);
  if (!name) return null;
  const mod = isMac ? event.metaKey : event.ctrlKey;
  const ctrl = isMac && event.ctrlKey;
  return [mod && 'Mod', ctrl && 'Ctrl', event.altKey && 'Alt', event.shiftKey && 'Shift', name]
    .filter(Boolean)
    .join('+');
}

function keyName({ key, code }: Pressed): string | null {
  if (['Shift', 'Control', 'Alt', 'Meta', 'Dead', 'Process'].includes(key)) return null;
  if (/^[a-z]$/i.test(key)) return key.toUpperCase();
  // Holding Option or Shift turns `key` into another character, while `code` is still the physical key.
  if (/^(Key|Digit)./.test(code)) return code.replace(/^(Key|Digit)/, '');
  if (code === 'Comma') return ',';
  if (code === 'Slash') return '/';
  if (code === 'Semicolon') return ';';
  if (code === 'Equal') return '=';
  if (code === 'Minus') return '-';
  if (code === 'Backslash') return '\\';
  if (code === 'Backquote') return '`';
  if (code === 'BracketLeft') return '[';
  if (code === 'BracketRight') return ']';
  return NAMES[key] ?? key;
}

/** If the user gave this command's default key to another, this one has no key. */
function keysOf(
  { id, shortcut }: Command,
  chosen: Record<string, string> | undefined,
): string | undefined {
  if (chosen?.[id] !== undefined) return chosen[id];
  const isTaken = !!shortcut && Object.values(chosen ?? {}).includes(shortcut);
  return isTaken ? undefined : shortcut;
}

/** The key assigned to the command, even while all shortcuts are off. */
export function assignedTo(command: Command): string | undefined {
  return keysOf(command, useSettings.getState().shortcuts);
}

/** The key that runs this command now. */
export function shortcutOf(command: Command): string | undefined {
  return useSettings.getState().shortcutsOn === false ? undefined : assignedTo(command);
}

export function useShortcut(id: string): string | undefined {
  const chosen = useSettings(({ shortcuts }) => shortcuts);
  const isOff = useSettings(({ shortcutsOn }) => shortcutsOn === false);
  const command = contributions('commands').find((command) => command.id === id);
  return (!isOff && command && keysOf(command, chosen)) || undefined;
}

export function commandFor(keys: string): Command | undefined {
  return contributions('commands').find(
    (command) => shortcutOf(command) === keys && isUsable(command),
  );
}

/** The other command holding this combination. */
export function ownerOf(keys: string, except: string): Command | undefined {
  return contributions('commands').find(
    (command) => command.id !== except && assignedTo(command) === keys,
  );
}

/** `null` returns to the default key, an empty string turns it off. A command holding the key loses it. */
export function setShortcut(id: string, keys: string | null): void {
  const shortcuts = { ...useSettings.getState().shortcuts };
  const put = (command: Command | undefined, next: string | null) => {
    if (!command) return;
    if (next === null || next === (command.shortcut ?? '')) delete shortcuts[command.id];
    else shortcuts[command.id] = next;
  };
  const all = contributions('commands');
  const command = all.find((one) => one.id === id);
  const next = keys ?? command?.shortcut;
  if (next) put(ownerOf(next, id), '');
  put(command, keys);
  changeSettings({ shortcuts });
}

/** A pane marked `data-own-keys="Mod+K Mod+F"` handles those keys itself while focus is inside. */
function isOwnedBy(target: Element, keys: string): boolean {
  const frame = target.closest?.<HTMLElement>('[data-own-keys]');
  if (!frame) return false;
  if (frame.dataset.ownKeys?.split(' ').includes(keys)) return true;
  return !!frame.parentElement && isOwnedBy(frame.parentElement, keys);
}

export function listenForShortcuts(): () => void {
  const handle = (event: KeyboardEvent) => {
    // While an input method is composing, this key belongs to it.
    if (event.isComposing) return;
    const target = event.target as Element;
    // Outside inputs, WebKit reads Backspace as going back a page, and the app disappears.
    const isTyping = target.closest?.('input, textarea, [contenteditable]');
    if (event.key === 'Backspace' && !isTyping) event.preventDefault();
    const keys = pressedKeys(event);
    // A lone key is for typing, except function keys.
    if (!keys || !(/^(Mod|Ctrl|Alt)\+/.test(keys) || /^(Shift\+)?F\d+$/.test(keys))) return;
    if (isOwnedBy(target, keys)) return;
    const command = commandFor(keys);
    if (!command || (isDialogOpen() && !command.inDialogs)) return;
    event.preventDefault();
    event.stopPropagation();
    if (!(event.repeat && command.once)) command.run();
  };
  window.addEventListener('keydown', handle, { capture: true });
  return () => window.removeEventListener('keydown', handle, { capture: true });
}
