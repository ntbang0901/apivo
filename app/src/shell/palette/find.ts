import { CLEAR, prepare, rate, wordsOf } from '@/search/match';
import { ratePath } from './address';
import { type Entry, GROUPS } from './entries';

export interface Group {
  /** `null` thì các dòng đứng thẳng ở đó, không có tên nhóm. */
  title: string | null;
  entries: Entry[];
}

/** Ký tự đầu tiên thu hẹp việc tìm về một loại. */
export const PREFIXES = ['>', '@', '#', '/'] as const;
export type Prefix = (typeof PREFIXES)[number];

export function split(query: string): { prefix: Prefix | null; text: string } {
  const prefix = PREFIXES.find((one) => query.startsWith(one)) ?? null;
  return { prefix, text: (prefix ? query.slice(1) : query).trim() };
}

const RECENT_SHOWN = 8;
/** Đủ để đứng trên những dòng cùng mức khớp, nhưng không vượt qua tên bắt đầu đúng bằng chữ đang gõ. */
const RECENT = 3;

type Rated = { entry: Entry; points: number };

/** `recent` là khóa của những thứ vừa dùng, mới nhất đứng đầu. */
export function find(query: string, pool: Entry[], recent: string[] = []): Group[] {
  const { prefix, text } = split(query);
  if (prefix === '#') return byTag(text, pool);
  if (prefix === '/') return byPath(`/${text}`, pool);
  const words = wordsOf(text);
  if (!words.length) return prefix ? grouped(pool) : startingList(pool, recent);
  const ranks = new Map(recent.map((key, index) => [key, RECENT - index / recent.length]));
  const rated = pool
    .map((entry): Rated => ({ entry, points: rate(words, entry.text) }))
    .filter(({ points }) => points > 0);
  const clear = rated.filter(({ points }) => points >= CLEAR * words.length);
  return ranked(
    (clear.length ? clear : rated).map(({ entry, points }) => ({
      entry,
      points: points + (ranks.get(entry.key) ?? 0),
    })),
  );
}

function startingList(pool: Entry[], recent: string[]): Group[] {
  const known = new Map(pool.map((entry) => [entry.key, entry]));
  const used = recent.flatMap((key) => known.get(key) ?? []).slice(0, RECENT_SHOWN);
  const rest = pool.filter((entry) => !used.includes(entry));
  return [...(used.length ? [{ title: GROUPS.recent(), entries: used }] : []), ...grouped(rest)];
}

/** Dòng khớp nhất đứng đầu bảng, và kéo cả nhóm của nó lên cùng. */
function ranked(rated: Rated[]): Group[] {
  return grouped(rated.toSorted((a, b) => b.points - a.points).map(({ entry }) => entry));
}

function grouped(entries: Entry[]): Group[] {
  const groups = new Map<Entry['kind'], Entry[]>();
  for (const entry of entries) {
    const list = groups.get(entry.kind);
    if (list) list.push(entry);
    else groups.set(entry.kind, [entry]);
  }
  return [...groups].map(([kind, entries]) => ({
    title: kind === 'typed' ? null : GROUPS[kind](),
    entries,
  }));
}

/** Từ đầu tiên tìm trong nhãn, các từ sau thu hẹp theo tên. */
function byTag(text: string, pool: Entry[]): Group[] {
  const [wanted = '', ...words] = wordsOf(text);
  return ranked(
    pool.flatMap((entry) => {
      const tags = entry.tags ?? [];
      const points = Math.max(0, ...tags.map((tag) => (wanted ? rate([wanted], prepare(tag)) : 1)));
      const name = words.length ? rate(words, entry.text) : 1;
      if (points === 0 || name === 0 || (wanted && points < CLEAR)) return [];
      return [{ entry: { ...entry, detail: tags.map((tag) => `#${tag}`).join(' ') }, points }];
    }),
  );
}

function byPath(text: string, pool: Entry[]): Group[] {
  return ranked(
    pool
      .filter(({ path }) => path !== undefined)
      .map((entry) => ({ entry, points: ratePath(text, entry.path ?? '') }))
      .filter(({ points }) => points > 0),
  );
}
