import type { HistoryEntry } from '@/engine/api';
import { isUnnamed } from '@/state/blank';
import { dayAround, dayTitle } from '../parts/days';

/** Một dòng trong danh sách: tên của ngày, hoặc một lần gửi. */
export type Row =
  { key: string; title: string; entry: null } | { key: string; title: null; entry: HistoryEntry };

export const DAY_HEIGHT = 28;
export const ENTRY_HEIGHT = 44;
export const heightOf = (row: Row | undefined): number => (row?.entry ? ENTRY_HEIGHT : DAY_HEIGHT);
export const keyOf = (id: number): string => `send-${id}`;

/** Gom các lần gửi theo ngày. Thứ tự giữ nguyên như nhận được, tức là mới nhất ở trên. */
export function rowsOf(entries: HistoryEntry[], now: number): Row[] {
  const rows: Row[] = [];
  let from = Number.POSITIVE_INFINITY;
  let to = Number.NEGATIVE_INFINITY;
  const days = new Set<number>();
  for (const entry of entries) {
    if (entry.at < from || entry.at >= to) {
      [from, to] = dayAround(entry.at);
      // Khóa theo ngày để dòng này đứng yên khi có lần gửi mới. Đồng hồ máy bị vặn lùi thì một ngày
      // có thể xuất hiện hai lần.
      const key = days.has(from) ? `day-${from}-${entry.id}` : `day-${from}`;
      days.add(from);
      rows.push({ key, title: dayTitle(entry.at, now), entry: null });
    }
    rows.push({ key: keyOf(entry.id), title: null, entry });
  }
  return rows;
}

/** Dài hơn nữa thì không dòng nào hiện hết, mà WebKit lại để trống cả dòng. */
const LONGEST = 300;

/** Địa chỉ để đọc lướt: bỏ `https://`, và hiện chữ có dấu thay vì `%C3%A1`. */
export function shownAddress(url: string): string {
  const text = url.replace(/^https?:\/\//i, '');
  try {
    return decodeURI(text).slice(0, LONGEST);
  } catch {
    return text.slice(0, LONGEST);
  }
}

/**
 * Chia địa chỉ ngay trước đoạn cuối của đường dẫn. Thiếu chỗ thì phần đầu bị lược trước, vì các lần gửi
 * thường cùng server và chỉ khác nhau ở đoạn cuối.
 */
export function splitAddress(address: string): [head: string, tail: string] {
  const path = address.search(/[?#]/);
  const end = path < 0 ? address.length : path;
  const slash = address.lastIndexOf('/', end - 2);
  return slash <= 0 ? [address, ''] : [address.slice(0, slash), address.slice(slash)];
}

/** Tên của request, hoặc chuỗi trống khi người dùng chưa đặt tên cho nó. */
export function nameOfEntry({ name }: HistoryEntry): string {
  return isUnnamed(name) ? '' : name;
}
