import { tsxLanguage, typescriptLanguage } from '@codemirror/lang-javascript';
import { describe, expect, it } from 'vitest';
import { FEATURES } from '@/features';
import { register } from '@/shell/registry';
import { type Dictionary, PLACE, vietnameseOf } from '.';
import { vietnamese as shared } from './vi';

const sources = import.meta.glob<string>(
  ['/src/**/*.{ts,tsx}', '!/src/**/*.test.*', '!/src/**/vietnamese.ts', '!/src/i18n/vi.ts'],
  { query: '?raw', import: 'default', eager: true },
);

/**
 * Vietnamese names kept as they are in both languages. The last two are column names that dataset
 * files written earlier still use.
 */
const SAME_EVERYWHERE = ['Tiếng Việt', 'Trần Thị Bưởi', 'cột_', 'khóa_khác'];

/** What the author might leave as sample text without accents, where the check for accents is blind. */
const UNACCENTED =
  /(?<![\p{L}\d])(khach|khong|nhom|truong|thanh|duong|cong-ty|noi-bo|tin-nhan|mat[-_]khau|dang[-_]nhap|don[-_]hang|san[-_]pham|(ten|tinh|trang|ngay|so)[-_]\p{Ll}+)(?!\p{L})/u;
const themes = import.meta.glob<string>('/src/styles/themes/*.json', {
  query: '?raw',
  import: 'default',
  eager: true,
});

const ESCAPES: Record<string, string> = { n: '\n', t: '\t' };
const unquote = (literal: string) =>
  literal.slice(1, -1).replace(/\\(.)/g, (_, char: string) => ESCAPES[char] ?? char);

function readTexts(path: string, source: string) {
  const { parser } = path.endsWith('.tsx') ? tsxLanguage : typescriptLanguage;
  const texts = { translated: [] as string[], computed: [] as string[], loose: [] as string[] };
  // Where the sentence handed to t() starts: its arguments are still walked, because they can call t() too.
  const sentences = new Set<number>();
  parser.parse(source).iterate({
    enter({ name, from, to, node }) {
      const text = source.slice(from, to);
      if (name === 'ArgList') {
        const call = node.parent;
        const first = node.firstChild?.nextSibling;
        if (call?.name !== 'CallExpression' || source.slice(call.from, from) !== 't') return;
        if (first?.name !== 'String') texts.computed.push(`${path}: t${text}`);
        else {
          sentences.add(first.from);
          texts.translated.push(unquote(source.slice(first.from, first.to)));
        }
        return;
      }
      if (sentences.has(from)) return;
      const isText = name === 'String' || name === 'TemplateString' || name === 'JSXText';
      const isKept = SAME_EVERYWHERE.some((kept) => text.includes(kept));
      const own = name === 'TemplateString' ? text.replace(/\$\{[^}]*\}/g, '') : text;
      if (isText && !isKept && (/[À-ỹĐđ]/.test(own) || UNACCENTED.test(own)))
        texts.loose.push(`${path}: ${text}`);
    },
  });
  return texts;
}

const read = Object.entries(sources).map(([path, source]) => readTexts(path, source));
const keys = [...new Set(read.flatMap(({ translated }) => translated))];
/** The values that really show. `{count:tab|tabs}` only picks a word and tells the reader no number. */
const shown = (text: string) => {
  const names = [...text.matchAll(PLACE)].flatMap(([, name, one]) => (one ? [] : name));
  return String([...new Set(names)].toSorted());
};

register(...FEATURES);

describe('the Vietnamese translation', () => {
  it('covers every sentence on screen', () => {
    expect(keys.length).toBeGreaterThan(500);
    expect(keys.filter((key) => vietnameseOf(key) === undefined)).toEqual([]);
  });

  it('translates each sentence once, because a later entry would replace it everywhere', () => {
    const all: [string, Dictionary][] = [
      ['i18n', shared],
      ...FEATURES.map((feature): [string, Dictionary] => [feature.id, feature.vietnamese ?? {}]),
    ];
    const seen = new Map<string, [string, string]>();
    const clashes: string[] = [];
    for (const [where, dictionary] of all) {
      for (const [text, value] of Object.entries(dictionary)) {
        const [before, first] = seen.get(text) ?? [where, value];
        if (first !== value) clashes.push(`${text}: ${before} "${first}", ${where} "${value}"`);
        else seen.set(text, [where, value]);
      }
    }
    expect(clashes).toEqual([]);
  });

  it('has no entry for a sentence that is gone', () => {
    const used = new Set(keys);
    const all = [shared, ...FEATURES.map(({ vietnamese }) => vietnamese ?? {})];
    expect(all.flatMap(Object.keys).filter((key) => !used.has(key))).toEqual([]);
  });

  it('keeps the placeholders', () => {
    expect(keys.filter((key) => shown(vietnameseOf(key) ?? key) !== shown(key))).toEqual([]);
  });

  it('leaves no Vietnamese outside t(), and t() always takes a literal', () => {
    expect(read.flatMap(({ loose }) => loose)).toEqual([]);
    expect(read.flatMap(({ computed }) => computed)).toEqual([]);
  });

  it('writes the same words one way', () => {
    const loose = /\bcannot\b|\bcould not\b|\p{L}’\p{L}|\bcurl\b|\bcolour|\bcancelled\b/iu;
    // The name of the tool is cURL. A lower-case `curl` is the command itself.
    const wrong = keys.filter((key) => loose.test(key.replaceAll('cURL', '')));
    expect(wrong).toEqual([]);
  });

  it('leaves no Vietnamese in the theme files except the Vietnamese names', () => {
    const lines = Object.values(themes).flatMap((text) => text.split('\n'));
    expect(lines.length).toBeGreaterThan(100);
    expect(lines.filter((line) => /[À-ỹĐđ]/.test(line) && !/^\s*"vi": /.test(line))).toEqual([]);
  });
});
