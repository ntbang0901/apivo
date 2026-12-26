import { t } from '@/i18n';
import { useSession } from '@/state/session';
import { toast } from '@/ui/toast';

type Undo = () => Promise<unknown> | unknown;

/** Những việc vừa làm với cây, mới nhất ở cuối. */
let done: Undo[] = [];
const KEPT = 50;

// Việc của workspace này không làm ngược lại được trong workspace khác.
useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id !== before.workspace?.id) done = [];
});

interface Options {
  description?: string | undefined;
  /** Không báo ở góc màn hình, nhưng phím hoàn tác vẫn làm ngược được. */
  quiet?: boolean;
}

/** Báo một việc vừa làm xong, kèm nút hoàn tác. Mỗi việc chỉ được làm ngược một lần. */
export function undoable(title: string, undo: Undo, { description, quiet }: Options = {}): void {
  const once = async () => {
    if (!done.includes(once)) {
      toast(t('Việc này thuộc workspace khác, mở lại workspace đó cũng không hoàn tác được nữa'));
      return;
    }
    done = done.filter((one) => one !== once);
    await undo();
  };
  done = [...done, once].slice(-KEPT);
  if (!quiet)
    toast(title, { description, action: { label: t('Hoàn tác'), run: () => void once() } });
}

/** Làm ngược việc gần nhất. */
export async function undoLast(): Promise<void> {
  const last = done.at(-1);
  if (last) await last();
  else toast(t('Không còn gì để hoàn tác'));
}
