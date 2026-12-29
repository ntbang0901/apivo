import { ENGINE } from './engine/vietnamese';

/** A `{…}` of the engine's format strings, or a doubled brace that stands for itself. */
const HOLE = /\{\{|\}\}|\{([^{}]*)\}/g;

/** Holes that carry another message rather than a name, a path or a number. */
const CAUSE = /^(reason|error|message|why|problem|trouble|hint|lost|source)$/;

/** Holes that carry what a person or a server named. It may hold spaces, and it reads the same in either language. */
const NAMED = /^(names?|path|file|folder|shown|wanted|scenario|variable|store|item|to|from)$/;

const QUOTE = /["“”'`]/;

interface Hole {
  /** Its name, or its position among the unnamed ones. */
  key: string;
  quoted: boolean;
}

interface Pattern {
  regex: RegExp;
  holes: Hole[];
  vietnamese: string;
  /** Letters written out, so the most specific pattern is tried first. */
  fixed: number;
}

function keys() {
  let next = 0;
  return (spec: string) => {
    const name = spec.split(':', 1).join('');
    if (name !== '') return name;
    next += 1;
    return String(next - 1);
  };
}

const escaped = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

function compile([english, vietnamese]: readonly [string, string]): Pattern {
  const holes: Hole[] = [];
  const key = keys();
  let source = '';
  let fixed = 0;
  let at = 0;
  for (const found of english.matchAll(HOLE)) {
    const before = english.slice(at, found.index);
    at = found.index + found[0].length;
    const literal = found[1] === undefined ? before + found[0].charAt(0) : before;
    source += escaped(literal);
    fixed += literal.length;
    if (found[1] === undefined) continue;
    holes.push({ key: key(found[1]), quoted: QUOTE.test(literal.slice(-1)) });
    source += '([\\s\\S]*?)';
  }
  source += escaped(english.slice(at));
  fixed += english.length - at;
  return { regex: new RegExp(`^${source}$`), holes, vietnamese, fixed };
}

let patterns: Pattern[] | null = null;
const compiled = () => {
  patterns ??= ENGINE.map(compile).toSorted((a, b) => b.fixed - a.fixed);
  return patterns;
};

/** A name, a path, a number or a list of them: reads the same in either language. */
const isData = (value: string) =>
  value
    .split(/, | › /)
    .every((part) => /^\S*$/.test(part) || /^\d[\d.,]* \S+$/.test(part) || /^[/~.]\S*/.test(part));

/** `null` when any part of it would be left in English. */
function filled(value: string, hole: Hole): string | null {
  if (hole.quoted || value === '' || NAMED.test(hole.key)) return value;
  const known = translateEngine(value);
  if (known !== null) return known;
  return !CAUSE.test(hole.key) && isData(value) ? value : null;
}

/**
 * A message can quote what a server sent, however long. Matching takes longer than linear time, and a
 * sentence written by the engine never gets near this.
 */
const LONGEST = 1000;

export function translateEngine(message: string): string | null {
  if (message.length > LONGEST) return null;
  for (const { regex, holes, vietnamese } of compiled()) {
    const found = regex.exec(message);
    if (!found) continue;
    const values = new Map<string, string>();
    const isWhole = holes.every((hole, index) => {
      const value = filled(found[index + 1] ?? '', hole);
      if (value !== null) values.set(hole.key, value);
      return value !== null;
    });
    if (!isWhole) continue;
    const key = keys();
    return vietnamese.replace(HOLE, (whole, spec: string | undefined) =>
      spec === undefined ? whole.charAt(0) : (values.get(key(spec)) ?? whole),
    );
  }
  return null;
}
