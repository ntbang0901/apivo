import type { GrpcMessage, GrpcMethod } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { docOf, editDoc } from '@/state/docs';
import { toastError } from '@/ui/toast';
import { undoable } from '../../parts/undo';
import { isStreaming, useCalls } from '../calls';
import { useDefinitions } from '../definitions';

export const messagesOf = (id: string): GrpcMessage[] => {
  const doc = docOf(id)?.doc;
  return doc?.kind === 'grpc' ? doc.messages : [];
};

export function setMessage(id: string, index: number, change: Partial<GrpcMessage>): void {
  const messages = messagesOf(id);
  const next = messages.length ? [...messages] : [{ name: '', text: '' }];
  const at = Math.min(index, next.length - 1);
  next[at] = { ...(next[at] as GrpcMessage), ...change };
  editDoc<'grpc'>(id, { messages: next });
}

/** The sample filled in per tab. A message still equal to it means the user composed nothing there. */
const filled = new Map<string, string>();

/**
 * Fills a sample message from the method's input type. Without `replace` it only fills a field that is empty
 * or still the previous method's sample, so composed text is not lost.
 */
export async function fillSample(id: string, method: GrpcMethod, replace = false): Promise<void> {
  const key = useDefinitions.getState()[id]?.view?.key;
  if (!key) return;
  // Unless it is a client stream, the editor is always the first message.
  const index = isStreaming(method.kind) ? (useCalls.getState().chosen[id] ?? 0) : 0;
  const before = messagesOf(id)[index]?.text ?? '';
  const isUntouched = !before.trim() || before === filled.get(id);
  if (!replace && !isUntouched) return;
  try {
    const text = await call('grpc.sample', { key, type: method.input });
    if ((messagesOf(id)[index]?.text ?? '') !== before) return;
    setMessage(id, index, { text });
    filled.set(id, text);
    if (!isUntouched) {
      undoable(t('Replaced with a sample message'), () => setMessage(id, index, { text: before }));
    }
  } catch (error) {
    toastError(t('Could not build a sample message'), error);
  }
}
