import { expect, it } from 'vitest';

const sheets = import.meta.glob<string>(['/src/**/*.css', '!/src/styles/tokens.css'], {
  query: '?raw',
  import: 'default',
  eager: true,
});

const code = import.meta.glob<string>('/src/**/*.{ts,tsx}', {
  query: '?raw',
  import: 'default',
  eager: true,
});
const tokens = import.meta.glob<string>('/src/styles/tokens.css', {
  query: '?raw',
  import: 'default',
  eager: true,
});

it('mọi biến CSS được dùng đều có nơi khai, thiếu thì nền và viền lặng lẽ biến mất', () => {
  // Ba biến này thư viện khung nổi đặt lên phần tử lúc chạy.
  const declared = new Set(['--anchor-width', '--available-height', '--available-width']);
  for (const text of [tokens, sheets, code].flatMap((files) => Object.values(files))) {
    for (const [, name = ''] of text.matchAll(/(--[\w-]+)['"]?\s*[:,]/g)) declared.add(name);
  }
  const found = Object.entries(sheets).flatMap(([path, css]) =>
    [...css.matchAll(/var\((--[\w-]+)\)/g)]
      .filter(([, name = '']) => !declared.has(name))
      .map(([, name]) => `${path}: ${name}`),
  );
  expect(found).toEqual([]);
});

it('cỡ theo cửa sổ dùng --vw, --vh và @container, vì vw, vh và @media không theo mức phóng', () => {
  const found = Object.entries(sheets).flatMap(([path, css]) =>
    [...css.matchAll(/^.*(?:\d[dls]?v(?:w|h|min|max)\b|@media[^{]*\b(?:width|height)\b).*$/gm)].map(
      ([line]) => `${path}: ${line.trim()}`,
    ),
  );
  expect(found).toEqual([]);
});
