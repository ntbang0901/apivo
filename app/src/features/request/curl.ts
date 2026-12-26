import { replaceText } from '@/editor/replaceText';
import type { CurlNote, RequestDoc } from '@/engine/api';
import { call } from '@/engine/client';
import { sentence, t } from '@/i18n';
import { findCommand, isUsable, runCommand } from '@/shell/registry';
import { docOf, editDoc, newRequest } from '@/state/docs';
import { inheritedAuth } from '@/state/inherited';
import { openItem, openTab, removeTab } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { toast, toastError } from '@/ui/toast';
import { NO_AUTH } from '../parts/authKinds';
import { fillEverything, isBlank } from './fill';

const MOST_TABS = 10;
const MOST_NOTES = 5;
/** Thời gian đọc, tính theo số chữ. */
const MS_PER_LETTER = 60;
const IMPORT = 'import.open';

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
    if (requests.length > MOST_TABS) return tooMany(requests.length);
    await place(id, requests, notes);
  } catch (error) {
    if (input.isConnected) replaceText(input, selectionStart, selectionEnd, text.trim());
    toastError(t('Chưa đọc được lệnh cURL'), error);
  }
}

async function place(id: string, requests: RequestDoc[], notes: CurlNote[]): Promise<void> {
  const parent = nodeOf(id)?.parent ?? docOf(id)?.parent ?? null;
  const levels = parent ? await call('item.lineage', { id: parent }) : [];
  const auth = inheritedAuth(levels);
  const lines = notes.map(({ place, text }) =>
    place ? `${sentence(place)}: ${text}` : sentence(text),
  );
  let guarded = requests;
  // Địa chỉ trong lệnh có thể của nơi khác, đừng gửi token của collection tới đó.
  if (auth && auth.value.type !== NO_AUTH && requests.some((request) => !request.auth)) {
    guarded = requests.map((request) => ({ ...request, auth: request.auth ?? { type: NO_AUTH } }));
    lines.push(t('Không dùng xác thực của {name} vì lệnh không có.', { name: auth.from.name }));
  }
  const doc = docOf(id)?.doc;
  if (doc?.kind !== 'request') return;
  const isFree = isBlank(doc);
  const [only] = guarded;
  if (guarded.length === 1 && only && isFree) {
    const undo = fillEverything(id, only);
    tell(t('Đã đọc lệnh cURL'), lines, { label: t('Hoàn tác'), run: undo });
    return;
  }
  const opened = guarded.map((request) => openNext(request, parent));
  justOpened = opened[0] ?? '';
  if (guarded.length === 1) {
    tell(t('Đã mở lệnh cURL ở tab mới'), lines, {
      label: t('Thay vào request đang mở'),
      run: () => replace(id, opened[0] ?? ''),
    });
    return;
  }
  if (isFree && !docOf(id)?.saved) removeTab({ type: 'item', id });
  openItem(opened[0] ?? '');
  tell(t('Đã mở {count} request từ lệnh cURL', { count: guarded.length }), lines);
}

/** Tên lấy theo địa chỉ như mọi request chưa đặt tên, nên sửa địa chỉ thì tên đổi theo. */
function openNext({ name: _, ...request }: RequestDoc, parent: string | null): string {
  const id = newRequest({}, parent);
  // Sửa sau khi tạo thì tab mang dấu chưa lưu, và đóng tab sẽ hỏi trước khi bỏ.
  editDoc<'request'>(id, request);
  openTab({ type: 'item', id }, { next: true });
  return id;
}

/** Đưa nội dung của tab vừa mở vào request ban đầu. */
function replace(id: string, draft: string): void {
  const doc = docOf(draft)?.doc;
  if (doc?.kind !== 'request' || !docOf(id)) {
    toast(t('Một trong hai request đã đóng nên không thay được'), { kind: 'warn' });
    return;
  }
  const undo = fillEverything(id, doc);
  removeTab({ type: 'item', id: draft });
  openItem(id);
  tell(t('Đã thay nội dung request'), [], { label: t('Hoàn tác'), run: undo });
}

function tell(title: string, notes: string[], action?: { label: string; run: () => void }): void {
  const shown = notes.slice(0, MOST_NOTES);
  const more = notes.length - shown.length;
  if (more) shown.push(t('Và {count} lưu ý khác.', { count: more }));
  const description = shown.join('\n');
  toast(title, {
    kind: shown.length ? 'warn' : 'ok',
    description,
    timeout: 8_000 + description.length * MS_PER_LETTER,
    action,
  });
}

function tooMany(count: number): void {
  const command = findCommand(IMPORT);
  const canImport = command && isUsable(command);
  toast(
    t('Có {count} lệnh cURL, nhiều hơn {most} tab mở được một lần', { count, most: MOST_TABS }),
    {
      kind: 'warn',
      description: canImport
        ? t('Dùng hộp thoại Nhập để đưa tất cả vào một collection.')
        : t('Dán lại từng phần, mỗi lần nhiều nhất {most} lệnh.', { most: MOST_TABS }),
      timeout: 12_000,
      action: canImport ? { label: t('Nhập'), run: () => runCommand(IMPORT) } : undefined,
    },
  );
}
