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

it('every CSS variable used has a definition, or backgrounds and borders silently vanish', () => {
  // The floating panel library sets these three variables on elements at run time.
  const declared = new Set(['--anchor-width', '--available-height', '--available-width']);
  // Color variables are generated at build time from theme files; `tokens.test.ts` keeps every theme
  // complete.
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

it('window-relative sizes use --vw, --vh and @container, since vw, vh and @media ignore zoom', () => {
  const found = Object.entries(sheets).flatMap(([path, css]) =>
    [...css.matchAll(/^.*(?:\d[dls]?v(?:w|h|min|max)\b|@media[^{]*\b(?:width|height)\b).*$/gm)].map(
      ([line]) => `${path}: ${line.trim()}`,
    ),
  );
  expect(found).toEqual([]);
});
