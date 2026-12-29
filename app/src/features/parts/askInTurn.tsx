import type { ReactNode } from 'react';
import type { Ask, AskAnswer } from '@/engine/api';
import { answerAsk, presentAsks } from '@/state/asks';
import { openDialog } from '@/ui/dialogs';

/** `'later'` sets the question aside without answering. */
export type Reply = (answer: AskAnswer | 'later') => void;

/**
 * Asks one kind of question in a dialog, the next only after this one is answered. Closing without choosing
 * refuses.
 */
export function askInTurn(
  type: Ask['about']['type'],
  render: (ask: Ask, reply: Reply) => ReactNode,
): void {
  let waiting: Ask[] = [];
  let shown: { id: number; withdraw: () => void } | null = null;

  const next = (): void => {
    const [ask, ...rest] = waiting;
    if (shown || !ask) return;
    waiting = rest;
    let isWithdrawn = false;
    void openDialog<AskAnswer | 'later'>((close) => {
      const withdraw = () => {
        isWithdrawn = true;
        close();
      };
      shown = { id: ask.id, withdraw };
      return render(ask, close);
    }).then((answer) => {
      shown = null;
      if (!isWithdrawn && answer !== 'later') void answerAsk(ask.id, answer ?? 'deny');
      next();
    });
  };

  presentAsks(type, {
    show: (ask) => {
      if (shown?.id === ask.id || waiting.some(({ id }) => id === ask.id)) return;
      waiting.push(ask);
      next();
    },
    hide: (id) => {
      waiting = waiting.filter((one) => one.id !== id);
      if (shown?.id === id) shown.withdraw();
    },
  });
}
