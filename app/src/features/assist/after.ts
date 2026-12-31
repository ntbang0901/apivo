import type { ChatMessage } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { offerKey, type TurnOffer, useTurnOffers } from '@/features/parts/askAgent';
import { onEngine } from '@/state/events';

/** The number of the message ending the turn that `prompt`, sent after `after`, started. */
export function endOf(messages: ChatMessage[], prompt: string, after: number): number | null {
  const asked = messages.find(
    ({ seq, entry }) => seq > after && entry.type === 'user' && entry.text === prompt,
  );
  if (!asked) return null;
  return messages.find(({ seq, entry }) => seq > asked.seq && entry.type === 'end')?.seq ?? null;
}

/** Runs `done` once the turn started by this message has ended, however long it takes. */
export function onTurnEnd(prompt: string, done: (chat: string, end: number) => void) {
  const isHere = whileHere();
  return (chat: string, after: number): void => {
    let isDone = false;
    let isReading = false;
    let isStale = false;
    const stop = onEngine('chatChanged', (event) => {
      if (event.chat === chat) void look();
    });
    const look = async () => {
      // A streaming answer announces itself many times a second.
      isStale = isReading;
      if (isReading || isDone) return;
      isReading = true;
      const view = await call('chat.read', { chat }).catch(() => null);
      isReading = false;
      const end = view ? endOf(view.messages, prompt, after) : null;
      if (end !== null || !isHere()) {
        isDone = true;
        stop();
        if (end !== null && isHere()) done(chat, end);
      } else if (isStale) void look();
    };
    void look();
  };
}

export function offerAfter(chat: string, end: number, offer: TurnOffer): void {
  useTurnOffers.setState(({ offers }) => ({
    offers: { ...offers, [offerKey(chat, end)]: offer },
  }));
}
