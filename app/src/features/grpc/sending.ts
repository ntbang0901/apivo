import { call } from '@/engine/client';
import { t } from '@/i18n';
import { outgoingOf } from '@/state/send';
import { toastError } from '@/ui/toast';
import { useCalls } from './calls';

export async function say(id: string, texts: string[]): Promise<void> {
  const current = useCalls.getState().running[id];
  if (!current?.canSend) return;
  try {
    for (const text of texts) await call('grpc.say', { send: current.send, text });
  } catch (error) {
    toastError(t("Couldn't send the message"), error);
  }
}

/** Pressing send must not take focus from the editor, so the next message can be typed. */
export const keepCaret = (event: { preventDefault: () => void }) => event.preventDefault();

export function chooseMessage(id: string, index: number): void {
  useCalls.setState(({ chosen }) => ({ chosen: { ...chosen, [id]: index } }));
}

/**
 * Called when a message is deleted or moved. The editor follows positions, so keeping its history would let
 * Mod+Z copy the moved message's text over the one now there.
 */
export function rearranged(id: string): void {
  useCalls.setState(({ arranged }) => ({
    arranged: { ...arranged, [id]: (arranged[id] ?? 0) + 1 },
  }));
}

/** The composed messages, in order. */
export function composedMessages(id: string): string[] {
  const doc = outgoingOf(id)?.doc;
  return doc?.kind === 'grpc' ? doc.messages.map((message) => message.text) : [];
}

export function sayChosen(id: string): Promise<void> {
  const messages = composedMessages(id);
  const index = Math.min(useCalls.getState().chosen[id] ?? 0, messages.length - 1);
  return say(id, [messages[index] ?? '{}']);
}

export async function finishSending(id: string): Promise<void> {
  const current = useCalls.getState().running[id];
  if (!current?.canSend) return;
  const running = { ...useCalls.getState().running, [id]: { ...current, canSend: false } };
  useCalls.setState({ running });
  try {
    await call('grpc.finish', { send: current.send });
  } catch (error) {
    toastError(t('Could not finish sending'), error);
  }
}
