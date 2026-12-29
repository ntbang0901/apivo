import type { Doc } from '@/engine/api';
import { call } from '@/engine/client';
import { formatNumber, t } from '@/i18n';
import { readEnvironment } from '@/state/environments';
import { type Asking, addGate, type Departure, type Warning } from '@/state/gates';
import { namedOr } from '@/ui/ItemName';

/** Methods that by the HTTP standard change nothing on the server. */
const SAFE = new Set(['GET', 'HEAD', 'OPTIONS', 'TRACE']);

/** More than this and a sentence naming them all is no longer read. */
const FEW = 2;

/** Asks before touching an environment marked as production. */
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
    ? t('A script also picks requests while it runs, and those may change data on the server.')
    : '';
  const sent = list
    ? t('It may also send {count} requests that change data on the server:', {
        count: list.length,
      })
    : others.length > 0 &&
      t('This send can also send {list}, which may change data on the server.', {
        list: others.map(({ method, name }) => `${method} ${name}`).join(', '),
      });
  // The list stands below the message, so what announces it comes last.
  const also = list ? join(later, sent) : join(sent, later);
  const name = namedOr(environment.name);
  const warning = isMessage ? messageWarning(name, also) : warningOf(send.doc, also, name);
  return warning && { ...warning, list };
}

/** gRPC does not say which methods are read only, so every call counts as possibly changing data. */
const mayChange = ({ method }: { method: string | null }): boolean =>
  method === null || !SAFE.has(method);

/** Nothing says what a server does with a message, so every message counts as one that may change data. */
const messageWarning = (name: string, also: string): Warning => ({
  title: t('Send a message in {name}?', { name }),
  message: join(
    t(
      'This is a production environment, and messages may change data on the server. Asked once per connection.',
    ),
    also,
  ),
  confirmLabel: t('Send anyway'),
});

function warningOf(doc: Doc, also: string, name: string): Warning | null {
  if (doc.kind === 'grpc') {
    const method = doc.method.trim().split('/').at(-1) ?? '';
    const own = t('This is a production environment, and this call can change data on the server.');
    return {
      title: t('Call {method} in {name}?', { method, name }),
      message: join(own, also),
      confirmLabel: t('Call anyway'),
    };
  }
  const method = doc.kind === 'request' ? doc.method.trim().toUpperCase() : '';
  const isOwn = doc.kind === 'request' && mayChange({ method });
  if (!isOwn && !also) return null;
  const own = isOwn
    ? t('This is a production environment, and {method} may change data on the server.', { method })
    : t('This is a production environment.');
  return {
    title: method
      ? t('Send {method} in {name}?', { method, name })
      : t('Send in {name}?', { name }),
    message: join(own, also),
    confirmLabel: t('Send anyway'),
  };
}

const join = (...sentences: (string | false)[]): string => sentences.filter(Boolean).join(' ');

/** A run is many requests, so it asks even if they only read. */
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
    title: t('Run in {name}?', { name: namedOr(environment.name) }),
    message: t(
      'This is a production environment. About to send {requests} {requests:request|requests}, iterations: {iterations}.',
      {
        requests: formatNumber(requests),
        iterations: formatNumber(iterations),
      },
    ),
    confirmLabel: t('Run anyway'),
  };
}
