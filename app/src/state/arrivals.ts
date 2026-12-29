import { LINK_SCHEME } from '@/brand/name';
import { call } from '@/engine/client';
import { platform } from '@/platform';
import { openLink, parseLink } from './links';
import { openPath, startAt } from './opening';

const isLink = (given: string) => given.toLowerCase().startsWith(`${LINK_SCHEME}:`);

/** Each opens before the next, and all wait for the app to finish opening. */
let turn: Promise<unknown> = Promise.resolve();

const take = async (): Promise<string[]> => (await platform.arrivals?.take()) ?? [];

async function openAll(given: string[]): Promise<void> {
  for (const one of given) await (isLink(one) ? openLink(one) : openPath(one));
}

/** `null` when this machine never opened the workspace the link points to. */
async function folderOf(link: string): Promise<string | null> {
  const id = parseLink(link)?.workspace;
  const known = await call('workspace.list').catch(() => []);
  return known.find((one) => one.id === id)?.path ?? null;
}

async function start(asked: string | null): Promise<void> {
  const given = await take();
  const [first] = given;
  if (asked || !first) await startAt(asked);
  else if (isLink(first)) await startAt(await folderOf(first));
  else await startAt(given.shift() ?? null);
  await openAll(given);
}

/**
 * Opens the app at what the user just handed it: clicking a link, dropping a folder on the app icon or typing
 * a command goes straight there. Otherwise the last place. `asked` is the folder of an extra window.
 */
export function begin(asked: string | null): void {
  platform.arrivals?.listen(() => {
    turn = turn.then(take).then(openAll);
  });
  turn = start(asked);
}
