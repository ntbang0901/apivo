import type { Doc, LinkDoc, LinkPart, RequestDoc } from '@/engine/api';
import { equal } from './equal';

/** The fields of each part that a linked request can write separately. Must match the engine. */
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

/** The part holding this field, `null` when the field cannot follow an original. */
export const partHolding = (field: string): LinkPart | null =>
  PARTS.find((part) => (FIELDS[part] as string[]).includes(field)) ?? null;

const samePart = (part: LinkPart, a: RequestDoc, b: RequestDoc): boolean =>
  FIELDS[part].every((field) => equal(a[field], b[field]));

/** The parts differing between two versions of a request. */
export const partsBetween = (a: RequestDoc, b: RequestDoc): LinkPart[] =>
  PARTS.filter((part) => !samePart(part, a, b));

/** `doc` with some parts taken from `from`. */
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

/** A copy in another request needs another ID, since examples are looked up by ID across the workspace. */
export const renewExamples = <D extends Partial<RequestDoc>>(doc: D): D =>
  doc.examples?.length
    ? { ...doc, examples: doc.examples.map((one) => ({ ...one, id: crypto.randomUUID() })) }
    : doc;

/** A part just edited is from now written separately, no longer following the original. */
export function claimChanges<D extends Doc>(before: Doc, after: D): D {
  if (before.kind !== 'request' || after.kind !== 'request' || !after.link) return after;
  return { ...after, link: addOwn(after.link, partsBetween(before, after)) };
}

/**
 * Like `claimChanges`, but a part edited then restored follows the original again. `kept` are parts the user
 * chose to write separately.
 */
export function claimTyped(before: Doc, after: Doc, saved: Doc | undefined, kept: LinkPart[]): Doc {
  const doc = claimChanges(before, after);
  if (doc.kind !== 'request' || !doc.link || saved?.kind !== 'request') return doc;
  const { link } = doc;
  const settled = [...(saved.link?.own ?? []), ...kept];
  const back = link.own.filter((part) => !settled.includes(part) && samePart(part, doc, saved));
  return back.length ? { ...doc, link: dropOwn(link, back) } : doc;
}

/** This linked copy differs only because its original changed, not because anyone edited it. */
export function onlyOriginChanged(before: Doc, after: Doc): boolean {
  if (before.kind !== 'request' || after.kind !== 'request' || !before.link) return false;
  const { own } = before.link;
  const changed = partsBetween(before, after);
  return equal(before.link, after.link) && !changed.some((part) => own.includes(part));
}
