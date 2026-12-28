import type { Doc } from '@/engine/api';
import { call } from '@/engine/client';
import { formatNumber, t } from '@/i18n';
import { readEnvironment } from '@/state/environments';
import { type Asking, addGate, type Departure, type Warning } from '@/state/gates';
import { namedOr } from '@/ui/ItemName';

/** Những method mà theo chuẩn HTTP không đổi gì ở server. */
const SAFE = new Set(['GET', 'HEAD', 'OPTIONS', 'TRACE']);

/** More than this and a sentence naming them all is no longer read. */
const FEW = 2;

/** Hỏi lại trước khi chạm vào môi trường được đánh dấu là thật. */
addGate('careful', async (departure, asking) => {
  const warning =
    'send' in departure ? await beforeSend(departure, asking) : await beforeRun(departure, asking);
  return warning && { warning };
});

async function beforeSend(
  { send, isMessage = false }: Extract<Departure, { send: unknown }>,
  asking: Asking,
): Promise<Warning | null> {
  if (asking.isConfirmed || !send.environment) return null;
  const environment = await readEnvironment(send.environment);
  if (!environment?.careful || !environment.confirmChanges) return null;
  // When this cannot be worked out, the send fails too and says why.
  const along = await call('request.sentAlong', send).catch(() => null);
  const changing = along?.requests.filter(mayChange) ?? [];
  const others = changing.map((one) => ({ method: one.method ?? 'gRPC', name: namedOr(one.name) }));
  const list = others.length > FEW ? others : undefined;
  const later = along?.chosenLater
    ? t('Có script chọn request lúc đang chạy, nên còn có thể gửi thêm và làm đổi dữ liệu.')
    : '';
  const sent = list
    ? t('Lần gửi này có thể còn gửi kèm {count} request, làm đổi dữ liệu ở server:', {
        count: list.length,
      })
    : others.length > 0 &&
      t('Lần gửi này có thể còn gửi kèm {list}, làm đổi dữ liệu ở server.', {
        list: others.map(({ method, name }) => `${method} ${name}`).join(', '),
      });
  // The list stands below the message, so what announces it comes last.
  const also = list ? join(later, sent) : join(sent, later);
  const name = namedOr(environment.name);
  const warning = isMessage ? messageWarning(name, also) : warningOf(send.doc, also, name);
  return warning && { ...warning, list };
}

/** gRPC không nói method nào chỉ đọc, nên lời gọi nào cũng tính là có thể đổi dữ liệu. */
const mayChange = ({ method }: { method: string | null }): boolean =>
  method === null || !SAFE.has(method);

/** Nothing says what a server does with a message, so every message counts as one that may change data. */
const messageWarning = (name: string, also: string): Warning => ({
  title: t('Gửi tin trong {name}?', { name }),
  message: join(
    t(
      'Đây là môi trường thật, và tin gửi đi có thể đổi dữ liệu ở server. Chỉ hỏi một lần cho mỗi lần nối.',
    ),
    also,
  ),
  confirmLabel: t('Vẫn gửi'),
});

function warningOf(doc: Doc, also: string, name: string): Warning | null {
  if (doc.kind === 'grpc') {
    const method = doc.method.trim().split('/').at(-1) ?? '';
    const own = t('Đây là môi trường thật, và lời gọi này có thể đổi dữ liệu ở server.');
    return {
      title: t('Gọi {method} trong {name}?', { method, name }),
      message: join(own, also),
      confirmLabel: t('Vẫn gọi'),
    };
  }
  const method = doc.kind === 'request' ? doc.method.trim().toUpperCase() : '';
  const isOwn = doc.kind === 'request' && mayChange({ method });
  if (!isOwn && !also) return null;
  const own = isOwn
    ? t('Đây là môi trường thật, và {method} có thể đổi dữ liệu ở server.', { method })
    : t('Đây là môi trường thật.');
  return {
    title: method
      ? t('Gửi {method} trong {name}?', { method, name })
      : t('Gửi trong {name}?', { name }),
    message: join(own, also),
    confirmLabel: t('Vẫn gửi'),
  };
}

const join = (...sentences: (string | false)[]): string => sentences.filter(Boolean).join(' ');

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
