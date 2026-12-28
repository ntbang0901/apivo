import { t } from '@/i18n';
import { useSession } from '@/state/session';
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
  /** How long the notice stays, in ms, when undo is the only way back. */
  timeout?: number | undefined;
}

/** Báo một việc vừa làm xong, kèm nút hoàn tác. Mỗi việc chỉ được làm ngược một lần. */
export function undoable(
  title: string,
  undo: Undo,
  { description, quiet, timeout }: Options = {},
): void {
  const one: Done = { undo };
  done = [...done, one].slice(-KEPT);
  if (quiet) return;
  const action = { label: t('Hoàn tác'), run: () => void takeBack(one) };
  one.hide = toast(title, { description, action, timeout });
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
