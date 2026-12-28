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

/** Tổ hợp phím vừa bấm ở dạng `Mod+Shift+P`, hoặc `null` khi mới bấm phím phụ. */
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
  // Giữ Option hay Shift làm `key` thành ký tự khác, còn `code` vẫn là phím vật lý.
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

/** Người dùng đã đưa phím gốc của lệnh này cho lệnh khác thì lệnh này không còn phím nào. */
function keysOf(
  { id, shortcut }: Command,
  chosen: Record<string, string> | undefined,
): string | undefined {
  if (chosen?.[id] !== undefined) return chosen[id];
  const isTaken = !!shortcut && Object.values(chosen ?? {}).includes(shortcut);
  return isTaken ? undefined : shortcut;
}

/** Phím đã gán cho lệnh, kể cả lúc người dùng đang tắt mọi phím tắt. */
export function assignedTo(command: Command): string | undefined {
  return keysOf(command, useSettings.getState().shortcuts);
}

/** Phím đang chạy được lệnh này. */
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

/** Lệnh khác đang giữ tổ hợp phím này. */
export function ownerOf(keys: string, except: string): Command | undefined {
  return contributions('commands').find(
    (command) => command.id !== except && assignedTo(command) === keys,
  );
}

/** `null` là quay về phím gốc, chuỗi trống là tắt. Lệnh đang giữ phím này sẽ mất nó. */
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

/** Khung nào ghi `data-own-keys="Mod+K Mod+F"` thì tự xử lý những phím đó khi con trỏ ở trong nó. */
function isOwnedBy(target: Element, keys: string): boolean {
  const frame = target.closest?.<HTMLElement>('[data-own-keys]');
  if (!frame) return false;
  if (frame.dataset.ownKeys?.split(' ').includes(keys)) return true;
  return !!frame.parentElement && isOwnedBy(frame.parentElement, keys);
}

export function listenForShortcuts(): () => void {
  const handle = (event: KeyboardEvent) => {
    // Bộ gõ tiếng Việt đang ghép chữ thì phím này là của nó.
    if (event.isComposing) return;
    const target = event.target as Element;
    // Ngoài ô nhập, WebKit hiểu Backspace là quay lại trang trước, và app biến mất.
    const isTyping = target.closest?.('input, textarea, [contenteditable]');
    if (event.key === 'Backspace' && !isTyping) event.preventDefault();
    const keys = pressedKeys(event);
    // Phím đơn là để gõ chữ, trừ các phím chức năng.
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
