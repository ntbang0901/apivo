import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { contrast, toLch } from './color';
import { THEME_VARIABLES, themeCss } from './themeCss';
import { THEMES, type Theme, themeById } from './themes';

const SURFACES = ['bg', 'surface', 'surface-2', 'surface-3'];
const weak = (colors: Record<string, string>, inks: string[], backs: string[], least: number) =>
  inks.flatMap((ink) =>
    backs
      .filter((back) => contrast(colors[ink] ?? '', colors[back] ?? '') < least)
      .map((back) => `${ink} trên ${back}`),
  );

describe.each(THEMES.map((theme) => [theme.id, theme] as const))('theme %s', (_, theme: Theme) => {
  const { colors, highContrast } = theme;
  const clear = highContrast ? 7 : 4.5;
  const methods = THEME_VARIABLES.filter((name) => name.startsWith('method-'));
  const syntax = THEME_VARIABLES.filter((name) => /^(syntax|code)-/.test(name));

  it('có đúng những biến màu mà app dùng', () => {
    expect(Object.keys(colors).toSorted()).toEqual(THEME_VARIABLES.toSorted());
    const hex = Object.entries(colors).filter(([name]) => !/^(shadow|scrim)/.test(name));
    expect(hex.filter(([, value]) => !/^#[0-9a-f]{6}$/.test(value))).toEqual([]);
  });

  it('chữ đọc được trên mọi nền mà nó có thể nằm', () => {
    expect(weak(colors, ['text', 'text-2', ...methods], SURFACES, clear)).toEqual([]);
    const inks = ['text-3', 'accent', ...syntax];
    expect(weak(colors, inks, ['bg', 'surface', 'surface-2'], clear)).toEqual([]);
    for (const kind of ['ok', 'warn', 'error', 'info', 'accent']) {
      const backs = ['surface', 'surface-2', `${kind}-soft`];
      expect(weak(colors, [kind], backs, clear)).toEqual([]);
    }
    const states = ['text-3', 'accent', 'ok', 'warn', 'error', 'info'];
    expect(weak(colors, states, ['bg', 'surface-3'], clear)).toEqual([]);
    expect(weak(colors, ['text'], ['selection', 'accent-soft'], clear)).toEqual([]);
    const softs = ['accent-soft', 'ok-soft', 'warn-soft', 'error-soft', 'info-soft'];
    expect(weak(colors, ['text-2'], softs, 4.5)).toEqual([]);
    expect(weak(colors, syntax, ['selection'], 3)).toEqual([]);
  });

  it('chữ trên nút đọc được, kể cả khi đang rê chuột', () => {
    expect(weak(colors, ['on-accent'], ['accent', 'accent-hover'], clear)).toEqual([]);
    const fills = ['accent-fill', 'accent-fill-hover'];
    expect(weak(colors, ['on-accent-fill'], fills, clear)).toEqual([]);
    expect(weak(colors, ['surface'], ['error', 'warn'], clear)).toEqual([]);
  });

  it('chữ đọc được trên nền rê, nền đang chọn, nút phụ, nút đang bấm và nút xóa', () => {
    expect(weak(colors, ['text', 'text-2', 'text-3', ...methods], ['hover'], clear)).toEqual([]);
    expect(weak(colors, ['text', 'text-2', ...methods], ['selected'], clear)).toEqual([]);
    const pressed = ['selected-hover', 'button', 'button-hover'];
    expect(weak(colors, ['text'], pressed, clear)).toEqual([]);
    expect(weak(colors, ['on-accent-fill'], ['accent-fill-active'], clear)).toEqual([]);
    expect(weak(colors, ['on-danger-fill'], ['danger-fill'], clear)).toEqual([]);
  });

  it('chấm báo trạng thái và viền nhấn thấy rõ trên mọi nền', () => {
    const rows = [...SURFACES, 'hover', 'selected', 'selected-hover'];
    expect(weak(colors, ['unsaved', 'ok-dot'], rows, 3)).toEqual([]);
    const marked = ['bg', 'surface', 'surface-2', 'hover', 'on-highlight'];
    expect(weak(colors, ['highlight'], marked, 3)).toEqual([]);
    expect(weak(colors, ['focus'], ['hover', 'selected', 'accent-soft'], 3)).toEqual([]);
  });

  it('vòng sáng khi nhận phím thấy rõ trên mọi nền', () => {
    expect(weak(colors, ['focus'], SURFACES, 3)).toEqual([]);
    if (!highContrast) return;
    expect(weak(colors, ['border'], ['surface', 'surface-2'], 3)).toEqual([]);
    expect(weak(colors, ['border-strong'], SURFACES, 4.5)).toEqual([]);
  });

  it('tăng tương phản của hệ điều hành thì viền và chữ mờ đậm lên theo màu của chính theme', () => {
    const more = { ...colors, ...theme.moreContrast };
    expect(weak(more, ['text-2', 'text-3'], SURFACES, 7)).toEqual([]);
    expect(weak(more, ['border'], ['surface'], 3)).toEqual([]);
    expect(weak(more, ['border-strong'], ['surface'], 4.5)).toEqual([]);
  });

  it('cặp sáng tối trỏ về nhau và khác phía', () => {
    if (!theme.pair) return;
    const other = themeById(theme.pair);
    expect([other?.pair, other?.kind === theme.kind]).toEqual([theme.id, false]);
  });
});

describe('CSS sinh từ các theme', () => {
  const css = themeCss(THEMES);
  /** Phần nằm giữa `selector {` và dấu đóng đầu tiên. */
  const blockOf = (source: string, selector: string) =>
    source.split(`${selector} {`)[1]?.split('}')[0] ?? '';

  it('mọi theme có đủ biến, cả bóng đổ và lớp phủ không viết bằng mã hex', () => {
    for (const { id, kind, colors } of THEMES) {
      const block = blockOf(css, `:root[data-theme='${id}']`);
      expect(block).toContain(`color-scheme: ${kind};`);
      for (const [name, value] of Object.entries(colors)) {
        expect(block).toContain(`--${name}: ${value};`);
      }
    }
  });

  it('trang chưa biết theme thì mặc theme mặc định theo sáng tối của máy', () => {
    expect(css).toContain(":root,\n:root[data-theme='ember-light'] {");
    const dark = css.split('@media (prefers-color-scheme: dark) {')[1] ?? '';
    expect(blockOf(dark, ':root:not([data-theme])')).toContain(
      `--bg: ${themeById('ember-dark')?.colors.bg};`,
    );
  });

  it('tăng tương phản lấy màu từ từng theme, không phải một bộ xám cho tất cả', () => {
    const more = css.split('@media (prefers-contrast: more) {')[1] ?? '';
    for (const { id, moreContrast } of THEMES) {
      expect(blockOf(more, `:root[data-theme='${id}']`)).toContain(
        `--border: ${moreContrast.border};`,
      );
    }
    const own = readFileSync('src/styles/tokens.css', 'utf8');
    expect(own).not.toMatch(/#[0-9a-f]{3,8}\b|prefers-contrast/i);
  });
});

it('bảng màu công khai đi kèm nguyên văn giấy phép và dòng bản quyền', () => {
  const licenses = readFileSync('src/styles/themes/LICENSES.txt', 'utf8');
  for (const theme of THEMES as (Theme & { copyright: string | null })[]) {
    if (theme.copyright) expect(licenses).toContain(theme.copyright);
  }
  expect(licenses.match(/The above copyright notice and this permission notice/g)).toHaveLength(3);
});

it('hai theme Cam có nút chính màu xanh, còn chấm chưa lưu vẫn màu cam', () => {
  for (const id of ['ember-light', 'ember-dark']) {
    const { colors } = themeById(id) as Theme;
    expect(colors['accent-fill'], id).toBe('#2f67cc');
    expect(toLch(colors.unsaved ?? '').hue, id).toBeCloseTo(toLch('#ff6c37').hue, 0);
  }
});

it('màu xanh cũ của app không còn ở đâu trong giao diện', () => {
  const files = import.meta.glob<string>(['/src/**/*.{ts,tsx,css,json}', '!/src/**/*.test.*'], {
    query: '?raw',
    import: 'default',
    eager: true,
  });
  const page = readFileSync('index.html', 'utf8');
  const found = [...Object.entries(files), ['index.html', page] as const]
    .filter(([, text]) => /#3b5bdb|#3350c4|#8ba2ff/i.test(text))
    .map(([path]) => path);
  expect(found).toEqual([]);
});
