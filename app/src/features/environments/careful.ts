import { call } from '@/engine/client';
import { formatNumber, t } from '@/i18n';
import { readEnvironment } from '@/state/environments';
import { type Asking, addGate, type Departure, type Warning } from '@/state/gates';
import { namedOr } from '@/ui/ItemName';

/** Những method mà theo chuẩn HTTP không đổi gì ở server. */
const SAFE = new Set(['GET', 'HEAD', 'OPTIONS', 'TRACE']);

/** Hỏi lại trước khi chạm vào môi trường được đánh dấu là thật. */
addGate('careful', async (departure, asking) => {
  const warning =
    'send' in departure ? await beforeSend(departure, asking) : await beforeRun(departure, asking);
  return warning && { warning };
});

async function beforeSend(
  { send }: Extract<Departure, { send: unknown }>,
  asking: Asking,
): Promise<Warning | null> {
  if (send.doc.kind !== 'request') return null;
  const method = send.doc.method.trim().toUpperCase();
  if (asking.isConfirmed || !send.environment || SAFE.has(method)) return null;
  const environment = await readEnvironment(send.environment);
  if (!environment?.careful || !environment.confirmChanges) return null;
  return {
    title: t('Gửi {method} trong {name}?', { method, name: namedOr(environment.name) }),
    message: t('Đây là môi trường thật, và {method} có thể đổi dữ liệu ở server.', { method }),
    confirmLabel: t('Vẫn gửi'),
  };
}

/** Một lần chạy là rất nhiều request, nên hỏi dù chúng chỉ đọc. */
async function beforeRun(
  { run }: Extract<Departure, { run: unknown }>,
  asking: Asking,
): Promise<Warning | null> {
  const chosen = run.config.environment ?? run.environment;
  if (asking.isConfirmed || !chosen) return null;
  const environment = await readEnvironment(chosen);
  if (!environment?.careful) return null;
  const { requests, iterations } = await call('run.size', run);
  return {
    title: t('Chạy trong {name}?', { name: namedOr(environment.name) }),
    message: t('Đây là môi trường thật. Sắp gửi {requests} request, số vòng: {iterations}.', {
      requests: formatNumber(requests),
      iterations: formatNumber(iterations),
    }),
    confirmLabel: t('Vẫn chạy'),
  };
}
