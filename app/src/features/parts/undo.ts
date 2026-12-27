import { t } from '@/i18n';
import { pressedKeys } from '@/shell/shortcuts';
import { useSession } from '@/state/session';
import { isDialogOpen } from '@/ui/dialogs';
import { toast } from '@/ui/toast';

type Undo = () => Promise<unknown> | unknown;

interface Done {
  undo: Undo;
  /** Cất lời báo có nút hoàn tác, vì nút đó hết tác dụng. */
  hide?: () => void;
}

/** Những việc vừa làm với cây, mới nhất ở cuối. */
let done: Done[] = [];
const KEPT = 50;

// Việc của workspace này không làm ngược lại được trong workspace khác.
useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  for (const { hide } of done) hide?.();
  done = [];
});

interface Options {
  description?: string | undefined;
  /** Không báo ở góc màn hình, nhưng phím hoàn tác vẫn làm ngược được. */
  quiet?: boolean;
}

/** Báo một việc vừa làm xong, kèm nút hoàn tác. Mỗi việc chỉ được làm ngược một lần. */
export function undoable(title: string, undo: Undo, { description, quiet }: Options = {}): void {
  const one: Done = { undo };
  done = [...done, one].slice(-KEPT);
  if (quiet) return;
  const action = { label: t('Hoàn tác'), run: () => void takeBack(one) };
  one.hide = toast(title, { description, action });
}

async function takeBack(one: Done): Promise<void> {
  if (!done.includes(one)) return;
  done = done.filter((other) => other !== one);
  one.hide?.();
  await one.undo();
}

/** Làm ngược việc gần nhất. */
export async function undoLast(): Promise<void> {
  const last = done.at(-1);
  if (last) await takeBack(last);
  else toast(t('Không còn gì để hoàn tác'));
}

/** Ô đang gõ chữ có phím hoàn tác của riêng nó. Vùng chữ chỉ đọc thì không. */
const isTyping = (target: EventTarget | null) =>
  target instanceof Element &&
  !!target.closest('input, textarea, [contenteditable]:not([aria-readonly="true"])');

// Nghe sau mọi khung có phím hoàn tác riêng, vì chúng chặn sự kiện trước khi nó tới đây.
window.addEventListener('keydown', (event) => {
  if (event.defaultPrevented || event.isComposing || pressedKeys(event) !== 'Mod+Z') return;
  if (!done.length || isDialogOpen() || isTyping(event.target)) return;
  event.preventDefault();
  void undoLast();
});
