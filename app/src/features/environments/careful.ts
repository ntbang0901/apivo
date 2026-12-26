import { t } from '@/i18n';
import { readEnvironment } from '@/state/environments';
import { addGate } from '@/state/gates';
import { confirm } from '@/ui/dialogs';

/** Những method mà theo chuẩn HTTP không đổi gì ở server. */
const SAFE = new Set(['GET', 'HEAD', 'OPTIONS', 'TRACE']);

/** Hỏi lại trước khi gửi request có thể đổi dữ liệu trong môi trường được đánh dấu là thật. */
addGate('careful', async (request, asking) => {
  if (request.doc.kind !== 'request') return request;
  const method = request.doc.method.trim().toUpperCase();
  if (asking.isConfirmed || !request.environment || SAFE.has(method)) return request;
  const environment = await readEnvironment(request.environment);
  if (!environment?.careful || !environment.confirmChanges) return request;
  asking.isConfirmed = await confirm({
    title: t('Gửi {method} trong {name}?', { method, name: environment.name }),
    message: t('Đây là môi trường thật, và {method} có thể đổi dữ liệu ở server.', { method }),
    confirmLabel: t('Vẫn gửi'),
    danger: true,
  });
  return asking.isConfirmed ? request : null;
});
