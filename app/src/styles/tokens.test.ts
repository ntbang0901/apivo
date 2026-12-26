import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

/** Vitest thay nội dung file CSS bằng chuỗi trống, nên phải đọc thẳng từ đĩa. */
const source = readFileSync('src/styles/tokens.css', 'utf8');

type Colors = Record<string, string>;

const read = (block: string): Colors =>
  Object.fromEntries(
    [...block.matchAll(/--([\w-]+):\s*(#[0-9a-f]{6})\b/g)].map(([, name = '', color = '']) => [
      name,
      color,
    ]),
  );
const blockOf = (selector: string) => source.split(`${selector} {`)[1]?.split('}')[0] ?? '';
const light = read(blockOf(':root'));
const dark = { ...light, ...read(blockOf(":root[data-theme='dark']")) };

function brightness(color: string): number {
  const [r = 0, g = 0, b = 0] = [1, 3, 5].map((at) => {
    const part = Number.parseInt(color.slice(at, at + 2), 16) / 255;
    return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(one: string, two: string): number {
  const [a, b] = [brightness(one), brightness(two)];
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}

const SURFACES = ['bg', 'surface', 'surface-2', 'surface-3'];

describe.each([
  ['sáng', light],
  ['tối', dark],
])('màu của nền %s', (_, colors) => {
  const weak = (texts: string[], surfaces: string[], least: number) =>
    texts.flatMap((text) =>
      surfaces
        .filter((surface) => contrast(colors[text] ?? '', colors[surface] ?? '') < least)
        .map((surface) => `${text} trên ${surface}`),
    );

  it('đọc được bảng màu', () => {
    expect(Object.keys(colors).length).toBeGreaterThan(30);
  });

  it('chữ đọc được trên mọi nền mà nó có thể nằm', () => {
    const methods = Object.keys(colors).filter((name) => name.startsWith('method-'));
    const syntax = Object.keys(colors).filter((name) => name.startsWith('syntax-'));
    expect(weak(['text', 'text-2', ...methods], SURFACES, 4.5)).toEqual([]);
    expect(weak(['text-3', 'accent', ...syntax], ['bg', 'surface', 'surface-2'], 4.5)).toEqual([]);
    for (const kind of ['ok', 'warn', 'error', 'info', 'accent']) {
      expect(weak([kind], ['surface', 'surface-2', `${kind}-soft`], 4.5)).toEqual([]);
    }
    expect(weak(['on-accent'], ['accent', 'accent-hover'], 4.5)).toEqual([]);
    expect(weak(['text'], ['selection', 'accent-soft'], 4.5)).toEqual([]);
  });

  it('vòng sáng khi nhận phím thấy rõ trên mọi nền', () => {
    expect(weak(['focus'], SURFACES, 3)).toEqual([]);
  });
});
