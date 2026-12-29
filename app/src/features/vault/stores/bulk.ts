import type { KeystoreEntry, VaultItemView } from '@/engine/api';
import { errorMessage } from '@/engine/client';
import { freeName } from '../rows';

export interface NewLink {
  name: string;
  place: string;
  /** The name of an item already taken from this very place, so it is not added again. */
  linked: string | null;
}

/** Item names are at most 200 characters, leaving room for the number added on clashes. */
const LONGEST = 190;

/** Vault item names cannot contain braces, and leading or trailing `/` only adds noise. */
const clean = (name: string) =>
  name
    .replace(/[{}]/g, '')
    .replace(/^\/+|\/+$/g, '')
    .trim();

/**
 * A Vault secret becomes one item per field, `<secret>.<field>`; a single field takes the secret name. In
 * other stores each chosen thing is one item.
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

/** Reads this many secrets at once, so hundreds are not awaited one by one. */
const TOGETHER = 8;

export interface Reading {
  links: NewLink[];
  /** A secret that cannot be read, for example the token lacks permission. */
  failed: { name: string; reason: string }[];
}

/**
 * In Vault each chosen thing is a secret that has to be read for its field names. `read` returns `undefined`
 * when the user gives up, and the whole round stops.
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
        // If the first few secrets fail the store is broken, and asking on only adds waiting.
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

/** Adds the prefix, and numbers names already used, including within the same round. */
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
