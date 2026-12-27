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
  scripts: ['scripts', 'checks'],
  settings: ['settings'],
  docs: ['description', 'tags'],
  examples: ['examples'],
};

const PARTS = Object.keys(FIELDS) as LinkPart[];

/** Phần chứa trường này, `null` khi trường đó không theo bản gốc được. */
export const partHolding = (field: string): LinkPart | null =>
  PARTS.find((part) => (FIELDS[part] as string[]).includes(field)) ?? null;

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

/** Bản sao đứng ở request khác thì phải mang ID khác, vì ví dụ được tìm theo ID trong cả workspace. */
export const renewExamples = <D extends Partial<RequestDoc>>(doc: D): D =>
  doc.examples?.length
    ? { ...doc, examples: doc.examples.map((one) => ({ ...one, id: crypto.randomUUID() })) }
    : doc;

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

/** Bản liên kết này khác đi chỉ vì bản gốc của nó đổi, chứ không ai sửa chính nó. */
export function onlyOriginChanged(before: Doc, after: Doc): boolean {
  if (before.kind !== 'request' || after.kind !== 'request' || !before.link) return false;
  const { own } = before.link;
  const changed = partsBetween(before, after);
  return equal(before.link, after.link) && !changed.some((part) => own.includes(part));
}
