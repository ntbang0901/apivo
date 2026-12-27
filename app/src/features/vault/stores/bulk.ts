import type { KeystoreEntry, VaultItemView } from '@/engine/api';
import { freeName } from '../rows';

export interface NewLink {
  name: string;
  place: string;
  /** Tên mục đã lấy từ đúng chỗ này, nên không thêm nữa. */
  linked: string | null;
}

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

/** Đặt tiền tố và thêm số vào những tên đã có người dùng, kể cả trong cùng một lượt. */
export function named(links: NewLink[], prefix: string, items: VaultItemView[]): NewLink[] {
  const taken = [...items];
  return links.map((link) => {
    if (link.linked !== null) return link;
    const name = freeName(`${prefix}${clean(link.name)}`, taken);
    taken.push({ name } as VaultItemView);
    return { ...link, name };
  });
}
