import type { Doc } from '@/engine/api';
import { t } from '@/i18n';
import { readEnvironment } from '@/state/environments';
import { addGate } from '@/state/gates';
import { confirm } from '@/ui/dialogs';

/** Những method mà theo chuẩn HTTP không đổi gì ở server. */
const SAFE = new Set(['GET', 'HEAD', 'OPTIONS', 'TRACE']);

/** Câu hỏi lại cho mục có thể đổi dữ liệu ở server, `null` cho mục không cần hỏi. */
function question(doc: Doc, name: string) {
  if (doc.kind === 'grpc') {
    // gRPC không nói method nào chỉ đọc, nên lời gọi nào cũng hỏi.
    const method = doc.method.trim().split('/').at(-1) ?? '';
    return {
      title: t('Gọi {method} trong {name}?', { method, name }),
      message: t('Đây là môi trường thật, và lời gọi này có thể đổi dữ liệu ở server.'),
      confirmLabel: t('Vẫn gọi'),
    };
  }
  if (doc.kind !== 'request') return null;
  const method = doc.method.trim().toUpperCase();
  if (SAFE.has(method)) return null;
  return {
    title: t('Gửi {method} trong {name}?', { method, name }),
    message: t('Đây là môi trường thật, và {method} có thể đổi dữ liệu ở server.', { method }),
    confirmLabel: t('Vẫn gửi'),
  };
}

/** Hỏi lại trước khi gửi hay gọi trong môi trường được đánh dấu là thật. */
addGate('careful', async (outgoing, asking) => {
  if (asking.isConfirmed || !outgoing.environment) return outgoing;
  const environment = await readEnvironment(outgoing.environment);
  if (!environment?.careful || !environment.confirmChanges) return outgoing;
  const asked = question(outgoing.doc, environment.name);
  if (!asked) return outgoing;
  asking.isConfirmed = await confirm({ ...asked, danger: true });
  return asking.isConfirmed ? outgoing : null;
});
