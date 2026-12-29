import { t } from '@/i18n';
import { useSession } from '@/state/session';
import { toast } from '@/ui/toast';

type Undo = () => Promise<unknown> | unknown;

interface Done {
  undo: Undo;
  /** Puts away messages with an undo button, since the button no longer works. */
  hide?: () => void;
}

/** Recent tree actions, newest last. */
let done: Done[] = [];
const KEPT = 50;

// An action of one workspace cannot be reversed in another.
useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  for (const { hide } of done) hide?.();
  done = [];
});

interface Options {
  description?: string | undefined;
  /** No corner notice, though the undo key still reverses it. */
  quiet?: boolean;
  /** How long the notice stays, in ms, when undo is the only way back. */
  timeout?: number | undefined;
}

/** Reports a finished action with an undo button. Each can be reversed once. */
export function undoable(
  title: string,
  undo: Undo,
  { description, quiet, timeout }: Options = {},
): void {
  const one: Done = { undo };
  done = [...done, one].slice(-KEPT);
  if (quiet) return;
  const action = { label: t('Undo'), run: () => void takeBack(one) };
  one.hide = toast(title, { description, action, timeout });
}

async function takeBack(one: Done): Promise<void> {
  if (!done.includes(one)) return;
  done = done.filter((other) => other !== one);
  one.hide?.();
  await one.undo();
}

/** Reverses the latest action. */
export async function undoLast(): Promise<void> {
  const last = done.at(-1);
  if (last) await takeBack(last);
  else toast(t('Nothing left to undo'));
}
