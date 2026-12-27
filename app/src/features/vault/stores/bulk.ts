import type { KeystoreEntry, VaultItemView } from '@/engine/api';
import { errorMessage } from '@/engine/client';
import { freeName } from '../rows';

export interface NewLink {
  name: string;
  place: string;
  /** Tên mục đã lấy từ đúng chỗ này, nên không thêm nữa. */
  linked: string | null;
}

/** Tên mục dài nhất 200 ký tự, chừa chỗ cho con số thêm vào khi trùng. */
const LONGEST = 190;

/** Tên mục trong két không chứa được ngoặc nhọn, và `/` đầu cuối chỉ làm rối. */
const clean = (name: string) =>
  name
    .replace(/[{}]/g, '')
    .replace(/^\/+|\/+$/g, '')
    .trim();

/**
 * Secret của Vault thành mỗi trường một mục `<secret>.<trường>`, chỉ một trường thì lấy tên secret. Kho
 * khác thì mỗi thứ đã chọn là một mục.
 */
export function linksOf(secret: string, fields: KeystoreEntry[]): NewLink[] {
  const [only] = fields;
  if (only && fields.length === 1) {
    return [{ name: secret, place: only.place, linked: only.linked }];
  }
  return fields.map(({ name, place, linked }) => ({
    name: `${secret}.${name}`,
    place,
    linked,
  }));
}

/** Đọc cùng lúc chừng này secret, để vài trăm secret không phải chờ từng cái. */
const TOGETHER = 8;

export interface Reading {
  links: NewLink[];
  /** Secret đọc không được, ví dụ token không có quyền. */
  failed: { name: string; reason: string }[];
}

/**
 * Với Vault mỗi thứ đã chọn là một secret, phải đọc mới biết tên các trường. `read` trả `undefined` khi
 * người dùng thôi, và cả lượt dừng theo.
 */
export async function readPicked(
  picked: ReadonlyMap<string, string>,
  read: (place: string) => Promise<KeystoreEntry[] | undefined>,
  onRead: (done: number) => void,
): Promise<Reading | undefined> {
  const all = [...picked];
  const found: NewLink[][] = [];
  const failed: Reading['failed'] = [];
  let next = 0;
  let good = 0;
  let isOver = false;
  let first: unknown;
  const work = async () => {
    for (let at = next++; !isOver && at < all.length; at = next++) {
      const [place, name] = all[at] as [string, string];
      try {
        const fields = await read(place);
        if (!fields) {
          isOver = true;
          return;
        }
        found[at] = linksOf(name, fields);
        good++;
      } catch (error) {
        first ??= error;
        failed.push({ name, reason: errorMessage(error) });
        // Mấy secret đầu đều hỏng thì là kho hỏng, hỏi tiếp chỉ thêm chờ.
        if (!good && failed.length >= TOGETHER) return;
      }
      onRead(good + failed.length);
    }
  };
  await Promise.all(Array.from({ length: TOGETHER }, work));
  if (isOver) return undefined;
  if (!good && first !== undefined) throw first;
  return { links: found.flat(), failed };
}

/** Đặt tiền tố và thêm số vào những tên đã có người dùng, kể cả trong cùng một lượt. */
export function named(links: NewLink[], prefix: string, items: VaultItemView[]): NewLink[] {
  const taken = [...items];
  return links.map((link) => {
    if (link.linked !== null) return link;
    const wanted = [...`${prefix}${clean(link.name)}`].slice(0, LONGEST).join('');
    const name = freeName(wanted.trim(), taken);
    taken.push({ name } as VaultItemView);
    return { ...link, name };
  });
}
