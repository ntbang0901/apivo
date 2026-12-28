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

/** Mẫu đã điền cho từng tab. Tin còn y như thế là người dùng chưa soạn gì vào đó. */
const filled = new Map<string, string>();

/**
 * Điền message mẫu theo kiểu nhận của method. Không `replace` thì chỉ điền vào ô còn trống hay còn
 * nguyên mẫu của method trước, để không mất chữ người dùng đã soạn.
 */
export async function fillSample(id: string, method: GrpcMethod, replace = false): Promise<void> {
  const key = useDefinitions.getState()[id]?.view?.key;
  if (!key) return;
  // Không phải luồng từ app lên thì ô soạn luôn là tin đầu.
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
