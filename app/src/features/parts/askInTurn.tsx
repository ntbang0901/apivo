import type { ReactNode } from 'react';
import type { Ask, AskAnswer } from '@/engine/api';
import { answerAsk, type Presenter, presentAsks, useAsks } from '@/state/asks';
import { openDialog } from '@/ui/dialogs';
import { isAskedInChat, useChatAsks } from './chatAsks';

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

  const presenter: Presenter = {
    show: (ask) => {
      if (isAskedInChat(ask)) return;
      if (shown?.id === ask.id || waiting.some(({ id }) => id === ask.id)) return;
      waiting.push(ask);
      next();
    },
    hide: (id) => {
      waiting = waiting.filter((one) => one.id !== id);
      if (shown?.id === id) shown.withdraw();
    },
  };
  presentAsks(type, presenter);
  // Opening or closing a conversation moves its questions between it and a dialog.
  useChatAsks.subscribe(({ onScreen }, before) => {
    if (onScreen === before.onScreen) return;
    for (const ask of useAsks.getState().list) {
      if (ask.about.type !== type || !ask.chat) continue;
      if (isAskedInChat(ask)) presenter.hide(ask.id);
      else presenter.show(ask);
    }
  });
}
