import { tsxLanguage, typescriptLanguage } from '@codemirror/lang-javascript';
import { describe, expect, it } from 'vitest';
import { FEATURES } from '@/features';
import { register } from '@/shell/registry';
import { englishOf, PLACE } from '.';

const sources = import.meta.glob<string>(
  ['/src/**/*.{ts,tsx}', '!/src/**/*.test.*', '!/src/**/english.ts', '!/src/i18n/en.ts'],
  { query: '?raw', import: 'default', eager: true },
);

/** Tên tiếng Việt cố ý giữ nguyên ở cả hai ngôn ngữ. */
const SAME_EVERYWHERE = ['Tiếng Việt', 'Trần Thị Bưởi'];

const ESCAPES: Record<string, string> = { n: '\n', t: '\t' };
const unquote = (literal: string) =>
  literal.slice(1, -1).replace(/\\(.)/g, (_, char: string) => ESCAPES[char] ?? char);

function readTexts(path: string, source: string) {
  const { parser } = path.endsWith('.tsx') ? tsxLanguage : typescriptLanguage;
  const texts = { translated: [] as string[], computed: [] as string[], loose: [] as string[] };
  parser.parse(source).iterate({
    enter({ name, from, to, node }) {
      const text = source.slice(from, to);
      if (name === 'ArgList') {
        const call = node.parent;
        const first = node.firstChild?.nextSibling;
        if (call?.name !== 'CallExpression' || source.slice(call.from, from) !== 't') return;
        const isLiteral = first?.name === 'String';
        if (!isLiteral) texts.computed.push(`${path}: t${text}`);
        else texts.translated.push(unquote(source.slice(first.from, first.to)));
        // Đi tiếp vào trong thì chuỗi vừa đọc sẽ bị tính là chữ chưa dịch.
        return !isLiteral;
      }
      const isText = name === 'String' || name === 'TemplateString' || name === 'JSXText';
      const isKept = SAME_EVERYWHERE.some((kept) => text.includes(kept));
      const own = name === 'TemplateString' ? text.replace(/\$\{[^}]*\}/g, '') : text;
      if (isText && !isKept && /[À-ỹĐđ]/.test(own)) texts.loose.push(`${path}: ${text}`);
    },
  });
  return texts;
}

const read = Object.entries(sources).map(([path, source]) => readTexts(path, source));
const keys = [...new Set(read.flatMap(({ translated }) => translated))];
const placeholders = (text: string) => [
  ...new Set([...text.matchAll(PLACE)].map(([, name]) => name)),
];

register(...FEATURES);

describe('bản tiếng Anh', () => {
  it('có đủ cho mọi câu trên màn hình', () => {
    expect(keys.length).toBeGreaterThan(500);
    expect(keys.filter((key) => englishOf(key) === undefined)).toEqual([]);
  });

  it('giữ nguyên các chỗ điền giá trị', () => {
    const wrong = keys.filter(
      (key) =>
        String(placeholders(englishOf(key) ?? key).toSorted()) !==
        String(placeholders(key).toSorted()),
    );
    expect(wrong).toEqual([]);
  });

  it('không sót chữ tiếng Việt nào nằm ngoài t(), và t() luôn nhận câu viết thẳng', () => {
    expect(read.flatMap(({ loose }) => loose)).toEqual([]);
    expect(read.flatMap(({ computed }) => computed)).toEqual([]);
  });
});
