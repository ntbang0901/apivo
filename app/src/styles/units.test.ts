import { expect, it } from 'vitest';

const sheets = import.meta.glob<string>(['/src/**/*.css', '!/src/styles/tokens.css'], {
  query: '?raw',
  import: 'default',
  eager: true,
});

it('cỡ theo cửa sổ dùng --vw, --vh và @container, vì vw, vh và @media không theo mức phóng', () => {
  const found = Object.entries(sheets).flatMap(([path, css]) =>
    [...css.matchAll(/^.*(?:\d[dls]?v(?:w|h|min|max)\b|@media[^{]*\b(?:width|height)\b).*$/gm)].map(
      ([line]) => `${path}: ${line.trim()}`,
    ),
  );
  expect(found).toEqual([]);
});
