import { afterEach, describe, expect, it } from 'vitest';
import { ACCENTS } from './accents';
import { contrast, toHex, toLch } from './color';
import { BACKGROUNDS, colorsFor, looksLikeDanger, wearLook, wearTheme } from './look';
import { THEMES, type Theme, themeById } from './themes';

const TINTS = ['none', 'soft', 'strong'] as const;
/** Colors users can pick that nobody should leave as is. */
const EXTREMES = [
  '#ffffff',
  '#000000',
  '#ffff00',
  '#fffde0',
  '#808080',
  '#ff0000',
  '#0000ff',
  '#00ff00',
];
const every = [...ACCENTS.map(({ value }) => value), ...EXTREMES];
const theme = (id: string) => themeById(id) as Theme;
const styleText = () => document.getElementById('workspace-look')?.textContent ?? '';

afterEach(() => {
  wearLook(null);
  wearTheme(theme('ember-light'));
});

it('converting between the two notations does not shift the color', () => {
  for (const color of [...EXTREMES, '#ff6c37', '#0e7478']) expect(toHex(toLch(color))).toBe(color);
});

describe.each(THEMES.map((one) => [one.id, one] as const))(
  'a workspace color on theme %s',
  (_, worn) => {
    const base = worn.colors;
    const clear = worn.highContrast ? 7 : 4.5;
    const worst = (colors: Record<string, string>, ink: string, backs = BACKGROUNDS) =>
      Math.min(...backs.map((back) => contrast(colors[ink] ?? '', colors[back] ?? '')));

    it.each(TINTS)('strength %s: accent and button stay readable', (tint) => {
      for (const accent of every) {
        const all = { ...base, ...colorsFor({ accent, tint }, worn) };
        const soft = [...BACKGROUNDS, 'accent-soft'];
        expect(worst(all, 'accent', soft), accent).toBeGreaterThanOrEqual(clear);
        for (const [ink, back] of [
          ['on-accent', 'accent'],
          ['on-accent', 'accent-hover'],
          ['on-accent-fill', 'accent-fill'],
          ['on-accent-fill', 'accent-fill-hover'],
          ['on-accent-fill', 'accent-fill-active'],
          ['on-highlight', 'highlight'],
        ] as const) {
          expect(worst(all, ink, [back]), `${accent} ${back}`).toBeGreaterThanOrEqual(clear);
        }
        const text = [...soft, 'selection'];
        const before = worst(base, 'text', text);
        expect(worst(all, 'text', text), accent).toBeGreaterThanOrEqual(Math.min(7, before) - 0.02);
      }
    });

    it.each(TINTS)('strength %s: other text is no harder to read than before', (tint) => {
      const inks = Object.keys(base).filter((name) =>
        /^(text|method|syntax|ok$|warn$|error$|info$)/.test(name),
      );
      for (const accent of every) {
        const all = { ...base, ...colorsFor({ accent, tint }, worn) };
        for (const ink of inks) {
          expect(worst(all, ink), `${accent} ${ink}`).toBeGreaterThanOrEqual(
            Math.min(clear, worst(base, ink)) - 0.02,
          );
        }
        const error = all.error ?? '';
        expect(Math.abs(toLch(error).hue - toLch(base.error ?? '').hue)).toBeLessThan(0.1);
      }
    });
  },
);

it("the Send button takes the workspace color rather than the theme's", () => {
  for (const worn of THEMES) {
    const colors = colorsFor({ accent: '#1f74d1', tint: 'none' }, worn);
    expect(colors['accent-fill'], worn.id).toBe(colors.accent);
    expect(colors['accent-fill'], worn.id).not.toBe(worn.colors['accent-fill']);
  }
});

it('the orange unsaved dot stays in a colored workspace, an accent-colored one follows', () => {
  const look = { accent: '#1f74d1', tint: 'none' as const };
  expect(colorsFor(look, theme('ember-dark')).unsaved).toBeUndefined();
  const colors = colorsFor(look, theme('dracula'));
  expect(colors.unsaved).toBe(colors.accent);
});

it('a clear enough color stays exactly as picked, a too pale one darkens', () => {
  const plain = { tint: 'none' as const };
  const light = theme('ember-light');
  expect(colorsFor({ ...plain, accent: '#7a1fa2' }, light).accent).toBe('#7a1fa2');
  expect(colorsFor({ ...plain, accent: '#fffde0' }, light).accent).not.toBe('#fffde0');
});

it("warns when the color is close to the production red, but not the app's orange", () => {
  expect(looksLikeDanger('#e5484d')).toBe(true);
  expect(looksLikeDanger('#ff6c37')).toBe(false);
  expect(ACCENTS.filter(({ value }) => looksLikeDanger(value))).toEqual([]);
});

it("no preset workspace color is easy to mistake for the app's orange", () => {
  const app = toLch('#ff6c37').hue;
  const near = ACCENTS.filter(({ value }) => {
    const { chroma, hue } = toLch(value);
    return chroma > 0.08 && Math.abs(hue - app) < 0.35;
  });
  expect(near).toEqual([]);
});

it("changing theme re-dresses the workspace color for it, removing it returns the theme's colors", () => {
  const look = { accent: '#0f8f8c', tint: 'soft' as const };
  wearLook(look);
  wearTheme(theme('dracula'));
  expect(document.documentElement.dataset.theme).toBe('dracula');
  const expected = colorsFor(look, theme('dracula'));
  expect(styleText()).toContain(`--accent:${expected.accent};`);
  expect(styleText()).toContain(`--surface:${expected.surface};`);
  wearLook({ accent: '', tint: 'none' });
  expect(document.getElementById('workspace-look')).toBeNull();
});

it("the workspace color does not undo the theme's high contrast additions", () => {
  wearTheme(theme('nord'));
  wearLook({ accent: '#1f74d1', tint: 'none' });
  const more = styleText().split('@media (prefers-contrast: more)')[1] ?? '';
  expect(more).toContain(`--border:${theme('nord').moreContrast.border}`);
  expect(more).toContain(`--text-2:${theme('nord').moreContrast['text-2']}`);
});

it('hover, selected and secondary button backgrounds tint with the workspace color while text stays readable', () => {
  const names = ['hover', 'selected', 'selected-hover', 'button', 'button-hover'];
  for (const worn of THEMES) {
    for (const accent of every) {
      const colors = colorsFor({ accent, tint: 'strong' }, worn);
      for (const name of names) {
        const before = contrast(worn.colors.text ?? '', worn.colors[name] ?? '');
        const after = contrast(colors.text ?? worn.colors.text ?? '', colors[name] ?? '');
        expect(after, `${worn.id} ${accent} ${name}`).toBeGreaterThanOrEqual(
          Math.min(worn.highContrast ? 7 : 4.5, before) - 0.05,
        );
      }
    }
  }
  const tinted = colorsFor({ accent: '#1f74d1', tint: 'strong' }, theme('ember-dark'));
  expect(tinted.hover).not.toBe(theme('ember-dark').colors.hover);
});
