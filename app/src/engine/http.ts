import { t } from '@/i18n';
import type { ApiError, Envelope } from './api';
import { EngineError, type Transport } from './client';

const RETRY = 1000;

/** Connects to `s1post-bridge` when the interface runs in a browser. */
export function httpTransport(token: string): Transport {
  const headers = { authorization: `Bearer ${token}` };
  let leaving = false;
  window.addEventListener('pagehide', () => {
    leaving = true;
  });
  window.addEventListener('pageshow', () => {
    leaving = false;
  });

  return {
    async call(workspace, method, params) {
      const reply = await fetch('/rpc', {
        method: 'POST',
        headers: { ...headers, 'content-type': 'application/json' },
        body: JSON.stringify({ workspace, method, params }),
        // When the page closes the browser cancels ordinary requests. Not always on, because this kind can
        // only send 64 KB in total at a time.
        keepalive: leaving,
      }).catch(() => {
        throw lost();
      });
      if (!reply.ok) throw lost(reply.status);
      const answer = (await reply.json()) as { ok: unknown } | { error: ApiError };
      if ('error' in answer) throw new EngineError(answer.error);
      return answer.ok;
    },

    listen(handler) {
      const stop = new AbortController();
      void follow(headers, stop.signal, handler);
      return () => stop.abort();
    },

    // The served page can read its own address, so the token is not put there.
    blobUrl: (name) =>
      name.startsWith('visualizer/') ? `/blob/${name}` : `/blob/${name}?token=${token}`,
  };
}

function lost(status?: number): EngineError {
  const message =
    status === 401
      ? t('This access code is out of date. Open the app with the latest address it printed.')
      : t("Can't reach the app's engine. It may have stopped.");
  return new EngineError({ code: 'internal', message, detail: null });
}

/** Listens forever; on disconnect it reconnects and tells the interface to reload from scratch. */
async function follow(
  headers: Record<string, string>,
  signal: AbortSignal,
  handler: (envelope: Envelope) => void,
): Promise<void> {
  for (let first = true; !signal.aborted; first = false) {
    try {
      const reply = await fetch('/events', { headers, signal });
      if (reply.ok && reply.body) {
        if (!first) handler({ workspace: null, event: { type: 'resync' } });
        for await (const line of lines(reply.body)) handler(JSON.parse(line) as Envelope);
      }
    } catch {
      // The engine is restarting, or has stopped listening.
    }
    if (!signal.aborted) await new Promise((done) => setTimeout(done, RETRY));
  }
}

export async function* lines(body: ReadableStream<Uint8Array>): AsyncGenerator<string> {
  const reader = body.getReader();
  const decoder = new TextDecoder();
  let rest = '';
  for (;;) {
    const { done, value } = await reader.read();
    if (done) return;
    const parts = (rest + decoder.decode(value, { stream: true })).split('\n');
    rest = parts.pop() ?? '';
    yield* parts.filter(Boolean);
  }
}
