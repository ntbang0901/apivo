import { expect, it } from 'vitest';
import { THEMES } from './themes';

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
  // Biến màu được sinh lúc build từ các file theme, `tokens.test.ts` giữ cho theme nào cũng đủ.
  for (const name of Object.keys(THEMES[0]?.colors ?? {})) declared.add(`--${name}`);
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
