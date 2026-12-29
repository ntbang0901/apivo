import { call } from '@/engine/client';
import { addGate } from '@/state/gates';
import { recall, remember } from '@/state/memory';

/** The server port for the first request, remembered across launches. */
const PORT = 'introSample';

const portOfLastTime = () => recall<number | null>(PORT, null, 'app');

/** The address of the small server on this machine, on the old port if it is still free. */
export async function openSample(): Promise<string> {
  const port = portOfLastTime();
  const { url } = await call('intro.sample', port ? { port } : {});
  remember(PORT, Number(new URL(url).port), 'app');
  return url;
}

// The first request stays in drafts and history after the app closes, while the server stops with the app.
// Resending starts it first, otherwise a newcomer only sees "could not connect".
addGate('introSample', async (departure) => {
  const port = portOfLastTime();
  if (!port || !('send' in departure) || !('url' in departure.send.doc)) return null;
  // Users often trim the path, so there may be nothing after the port.
  const [, asked] = /^http:\/\/127\.0\.0\.1:(\d+)(?:[/?#]|$)/.exec(departure.send.doc.url) ?? [];
  if (Number(asked) === port) await openSample();
  return null;
});
