import { replaceText } from '@/editor/replaceText';
import type { CurlNote, RequestDoc } from '@/engine/api';
import { call } from '@/engine/client';
import { sentence, t } from '@/i18n';
import { docOf, newRequest } from '@/state/docs';
import { inheritedAuth } from '@/state/inherited';
import { activeItem, discardTab, openItem, openTab } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { namedOr } from '@/ui/ItemName';
import { toast, toastError } from '@/ui/toast';
import { importText } from '../import/open';
import { NO_AUTH } from '../parts/authKinds';
import { fillEverything, isBlank } from './fill';
import { parentForNew } from './start';

const MOST_TABS = 10;
const MOST_NOTES = 5;
/** Thời gian đọc, tính theo số chữ. */
const MS_PER_LETTER = 60;

/** Có thể còn dấu nhắc của cửa sổ dòng lệnh đứng trước: `$ `, `an@may ~ % `, `PS C:\>`, `C:\>`. */
const COMMAND =
  /^(?:(?:[^\s@'"]+@[^'"]*)?[$%#❯]\s+|➜[^'"]*\s|(?:PS\s|[a-z]:\\)[^>]*>\s*)?curl(?:\.exe)?\s+\S/i;

let justOpened = '';
/** Tab mới mở từ lệnh vừa dán thì ô địa chỉ nhận con trỏ, để bấm Enter là gửi như khi dán tại chỗ. */
export const isJustOpened = (id: string): boolean => id === justOpened;

/** Dòng đầu tiên, sau các dòng trống và dòng chú thích, là một lệnh curl. */
export function isCurl(text: string): boolean {
  const lines = text.split('\n').map((line) => line.trim());
  return COMMAND.test(lines.find((line) => line && !line.startsWith('#')) ?? '');
}

/** Đọc lệnh curl vừa dán vào ô địa chỉ của request `id`. Dán không đọc được thì vẫn vào ô như chữ. */
export async function pasteCurl(
  id: string,
  text: string,
  input: HTMLTextAreaElement,
): Promise<void> {
  const { selectionStart, selectionEnd } = input;
  try {
    const { requests, notes } = await call('curl.parse', { text });
    if (requests.length > MOST_TABS) return tooMany(requests.length, text);
    await place(id, requests, notes);
  } catch (error) {
    if (input.isConnected) replaceText(input, selectionStart, selectionEnd, text.trim());
    toastError(t("Couldn't read the cURL command"), error);
  }
}

/** Mở hết thành tab thì quá nhiều, nên phải đi qua hộp Nhập. */
export const isTooMany = (requests: RequestDoc[]): boolean => requests.length > MOST_TABS;

/** Tên của việc mở các request đọc được từ lệnh curl. */
export function titleFor(requests: RequestDoc[]): string {
  const count = requests.length;
  if (isTooMany(requests)) return t('Import {count} requests from the cURL command', { count });
  if (count > 1) return t('Create {count} requests from the cURL command', { count });
  return t('Create a request from the cURL command');
}

/**
 * Mở các request đọc được từ lệnh `text` thành tab mới, cạnh tab đang mở. Nhiều quá thì mời đưa vào
 * một collection.
 */
export async function openCurl(
  requests: RequestDoc[],
  notes: CurlNote[],
  text: string,
): Promise<void> {
  if (isTooMany(requests)) return importText(text);
  const before = activeItem();
  const parent = parentForNew();
  const { guarded, lines } = await guard(requests, notes, parent);
  openItem(openAll(before, guarded, parent));
  if (!lines.length) return;
  const count = guarded.length;
  tell(
    count > 1
      ? t('Opened {count} {count:request|requests} from cURL commands', { count })
      : t('cURL command opened in a new tab'),
    lines,
  );
}

export const describeNote = ({ place, text }: CurlNote): string =>
  place ? `${sentence(place)}: ${text}` : sentence(text);

/** Địa chỉ trong lệnh có thể của nơi khác, đừng gửi token của collection tới đó. */
async function guard(requests: RequestDoc[], notes: CurlNote[], parent: string | null) {
  const levels = parent ? await call('item.lineage', { id: parent }) : [];
  const auth = inheritedAuth(levels);
  const lines = notes.map(describeNote);
  if (!auth || auth.value.type === NO_AUTH || requests.every((request) => request.auth)) {
    return { guarded: requests, lines };
  }
  lines.push(
    t("Not using the auth of {name} because the command doesn't have any.", {
      name: namedOr(auth.from.name),
    }),
  );
  const none = { type: NO_AUTH };
  return { guarded: requests.map((one) => ({ ...one, auth: one.auth ?? none })), lines };
}

async function place(id: string, requests: RequestDoc[], notes: CurlNote[]): Promise<void> {
  const parent = nodeOf(id)?.parent ?? docOf(id)?.parent ?? null;
  const { guarded, lines } = await guard(requests, notes, parent);
  const doc = docOf(id)?.doc;
  if (doc?.kind !== 'request') return;
  const isFree = isBlank(doc);
  const [only] = guarded;
  if (guarded.length === 1 && only && isFree) {
    const undo = fillEverything(id, only);
    tell(t('cURL command read'), lines, { label: t('Undo'), run: undo });
    return;
  }
  const first = openAll(id, guarded, parent);
  if (guarded.length === 1) {
    tell(t('cURL command opened in a new tab'), lines, {
      label: t('Put into the open request'),
      run: () => replace(id, first),
    });
    return;
  }
  if (isFree && !docOf(id)?.saved) discardTab(id);
  openItem(first);
  tell(
    t('Opened {count} {count:request|requests} from cURL commands', { count: guarded.length }),
    lines,
  );
}

/** Mở từng request thành một tab, xếp liền sau `before`. Trả về ID của tab đầu tiên. */
function openAll(before: string | null, requests: RequestDoc[], parent: string | null): string {
  const opened: string[] = [];
  for (const { name: _, ...request } of requests) {
    // Tên lấy theo địa chỉ như mọi request chưa đặt tên, nên sửa địa chỉ thì tên đổi theo.
    const id = newRequest(request, parent);
    const after = opened.at(-1) ?? before;
    openTab({ type: 'item', id }, after ? { after: { type: 'item', id: after } } : {});
    opened.push(id);
  }
  justOpened = opened[0] ?? '';
  return justOpened;
}

/** Đưa nội dung của tab vừa mở vào request ban đầu. */
function replace(id: string, draft: string): void {
  const doc = docOf(draft)?.doc;
  if (doc?.kind !== 'request' || !docOf(id)) {
    toast(t("One of the two requests is closed, so the content can't be replaced"), {
      kind: 'warn',
    });
    return;
  }
  const undo = fillEverything(id, doc);
  discardTab(draft);
  openItem(id);
  tell(t('Request content replaced'), [], { label: t('Undo'), run: undo });
}

function tell(title: string, notes: string[], action?: { label: string; run: () => void }): void {
  const shown = notes.slice(0, MOST_NOTES);
  const more = notes.length - shown.length;
  if (more) shown.push(t('And {count} more {count:note|notes}.', { count: more }));
  const description = shown.join('\n');
  toast(title, {
    kind: shown.length ? 'warn' : 'ok',
    description,
    timeout: 8_000 + description.length * MS_PER_LETTER,
    action,
  });
}

function tooMany(count: number, text: string): void {
  toast(
    t('{count} cURL commands, more than the {most} tabs that can open at once', {
      count,
      most: MOST_TABS,
    }),
    {
      kind: 'warn',
      description: t('Use the Import dialog to put them all in one collection.'),
      timeout: 12_000,
      action: { label: t('Import'), run: () => importText(text) },
    },
  );
}
