import type { Doc, LinkDoc, LinkPart, RequestDoc } from '@/engine/api';
import { equal } from './equal';

/** Các trường của từng phần mà một request theo bản gốc hoặc viết riêng được. Phải khớp với phần ruột. */
const FIELDS: Record<LinkPart, (keyof RequestDoc)[]> = {
  name: ['name'],
  address: ['method', 'url'],
  params: ['params', 'pathParams'],
  auth: ['auth'],
  headers: ['headers'],
  body: ['body', 'savedBodies'],
  scripts: ['scripts'],
  settings: ['settings'],
  docs: ['description', 'tags'],
  examples: ['examples'],
};

const PARTS = Object.keys(FIELDS) as LinkPart[];

const samePart = (part: LinkPart, a: RequestDoc, b: RequestDoc): boolean =>
  FIELDS[part].every((field) => equal(a[field], b[field]));

/** Những phần khác nhau giữa hai bản của một request. */
export const partsBetween = (a: RequestDoc, b: RequestDoc): LinkPart[] =>
  PARTS.filter((part) => !samePart(part, a, b));

/** `doc` với vài phần lấy từ `from`. */
export function withParts(doc: RequestDoc, from: RequestDoc, parts: LinkPart[]): RequestDoc {
  const fields = parts.flatMap((part) => FIELDS[part]);
  return { ...doc, ...Object.fromEntries(fields.map((field) => [field, from[field]])) };
}

const inOrder = (parts: Iterable<LinkPart>): LinkPart[] => {
  const wanted = new Set(parts);
  return PARTS.filter((part) => wanted.has(part));
};

export const addOwn = ({ to, own }: LinkDoc, parts: LinkPart[]): LinkDoc => ({
  to,
  own: inOrder([...own, ...parts]),
});

export const dropOwn = ({ to, own }: LinkDoc, parts: LinkPart[]): LinkDoc => ({
  to,
  own: own.filter((part) => !parts.includes(part)),
});

/** Phần nào vừa bị sửa thì từ giờ là viết riêng, không theo bản gốc nữa. */
export function claimChanges<D extends Doc>(before: Doc, after: D): D {
  if (before.kind !== 'request' || after.kind !== 'request' || !after.link) return after;
  return { ...after, link: addOwn(after.link, partsBetween(before, after)) };
}

/**
 * Như `claimChanges`, nhưng phần được sửa rồi trả về như cũ thì lại theo bản gốc. `kept` là những
 * phần người dùng đã chọn viết riêng.
 */
export function claimTyped(before: Doc, after: Doc, saved: Doc | undefined, kept: LinkPart[]): Doc {
  const doc = claimChanges(before, after);
  if (doc.kind !== 'request' || !doc.link || saved?.kind !== 'request') return doc;
  const { link } = doc;
  const settled = [...(saved.link?.own ?? []), ...kept];
  const back = link.own.filter((part) => !settled.includes(part) && samePart(part, doc, saved));
  return back.length ? { ...doc, link: dropOwn(link, back) } : doc;
}

/**
 * Bản gốc vừa đổi trong khi ở đây còn chữ chưa lưu: giữ phần đang sửa, phần còn lại lấy bản mới.
 * `null` khi cả hai bên cùng sửa một phần viết riêng, lúc đó chỉ người dùng mới chọn được.
 */
export function rebase(now: Doc, saved: Doc, fresh: Doc): Doc | null {
  if (now.kind !== 'request' || saved.kind !== 'request' || fresh.kind !== 'request') return null;
  if (!saved.link) return null;
  const mine = partsBetween(saved, now);
  const own = saved.link.own;
  const theirs = partsBetween(saved, fresh).filter((part) => own.includes(part));
  if (mine.some((part) => theirs.includes(part) && !samePart(part, now, fresh))) return null;
  const link = fresh.link && now.link ? addOwn(fresh.link, now.link.own) : fresh.link;
  return { ...withParts(fresh, now, mine), kind: 'request', link: link ?? null };
}
