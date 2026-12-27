import { LINK_SCHEME } from '@/brand/name';
import { call } from '@/engine/client';
import { platform } from '@/platform';
import { openLink, parseLink } from './links';
import { openPath, startAt } from './opening';

const isLink = (given: string) => given.toLowerCase().startsWith(`${LINK_SCHEME}:`);

/** Mỗi thứ mở xong rồi mới tới thứ sau, và tất cả đợi app mở xong. */
let turn: Promise<unknown> = Promise.resolve();

const take = async (): Promise<string[]> => (await platform.arrivals?.take()) ?? [];

async function openAll(given: string[]): Promise<void> {
  for (const one of given) await (isLink(one) ? openLink(one) : openPath(one));
}

/** `null` khi máy này chưa từng mở workspace mà link chỉ tới. */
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
 * Mở app ở đúng thứ người dùng vừa đưa: bấm một link, thả thư mục vào biểu tượng của app hay gõ lệnh
 * thì vào thẳng đó. Không có gì thì về chỗ làm lần trước. `asked` là thư mục của cửa sổ mở thêm.
 */
export function begin(asked: string | null): void {
  platform.arrivals?.listen(() => {
    turn = turn.then(take).then(openAll);
  });
  turn = start(asked);
}
