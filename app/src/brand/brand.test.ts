import { tsxLanguage, typescriptLanguage } from '@codemirror/lang-javascript';
import { render } from '@testing-library/react';
import { createElement } from 'react';
import { afterEach, describe, expect, it } from 'vitest';
import { addVietnamese, setLanguage, t } from '@/i18n';
import core from '../../../crates/core/src/brand.rs?raw';
import page from '../../index.html?raw';
import window from '../../src-tauri/tauri.conf.json?raw';
import { fillPage } from './boot';
import { Mark } from './Mark';
import { APP_NAME, COMMAND, LINK_SCHEME, MANIFEST, OLD_NAME } from './name';

const sources = import.meta.glob<string>(
  ['/src/**/*.{ts,tsx}', '!/src/**/*.test.*', '!/src/brand/**', '!/src/engine/api.ts'],
  { query: '?raw', import: 'default', eager: true },
);

/** Internal names: drag types and memory keys. Users never see them. */
const INTERNAL = /^'(x-apivo[\w-]*|application\/x-apivo-[\w-]+|apivo |apivo\.theme)'$/;
/** In these files a bare `'apivo'` is the code of an option, not text to read. */
const IDS = ['/src/features/export/index.ts', '/src/features/settings/keyboards.ts'];

/** The earlier name is only for reading what carries it, so writing either one literally is caught. */
const named = new RegExp(`${APP_NAME}|${OLD_NAME}`, 'i');

function written(path: string, source: string): string[] {
  // Parsing every file is slow, and a file that never mentions a name has nothing to find.
  if (!named.test(source)) return [];
  const { parser } = path.endsWith('.tsx') ? tsxLanguage : typescriptLanguage;
  const found: string[] = [];
  parser.parse(source).iterate({
    enter({ name, from, to }) {
      if (!['String', 'TemplateString', 'JSXText', 'JSXAttributeValue'].includes(name)) return;
      const text = source.slice(from, to);
      const own = name === 'TemplateString' ? text.replace(/\$\{[^}]*\}/g, '') : text;
      if (!named.test(own) || INTERNAL.test(own)) return;
      if (own === `'${COMMAND}'` && IDS.includes(path)) return;
      found.push(`${path}: ${text}`);
    },
  });
  return found;
}

afterEach(() => setLanguage('en'));

describe('the app name', () => {
  it('names the command, links and the workspace file', () => {
    expect([APP_NAME, COMMAND, LINK_SCHEME, MANIFEST]).toEqual([
      'apivo',
      'apivo',
      'apivo',
      'apivo.yaml',
    ]);
  });

  it('the window, the bundle name and sentences written by the engine use that same name', () => {
    const { productName, app } = JSON.parse(window);
    expect([productName, app.windows[0].title]).toEqual([APP_NAME, APP_NAME]);
    expect(core).toContain(`pub const APP_NAME: &str = "${APP_NAME}";`);
    expect(core).toContain(`pub const COMMAND: &str = "${COMMAND}";`);
    expect(core).toContain(`pub const OLD_NAME: &str = "${OLD_NAME}";`);
  });

  it('is not written literally in any interface text', () => {
    expect(Object.entries(sources).flatMap(([path, source]) => written(path, source))).toEqual([]);
  });

  it('is filled in by t() in both languages', () => {
    addVietnamese({ 'Open the {app} {manifest} with {cli}': 'Mở {manifest} của {app} bằng {cli}' });
    const say = () => t('Open the {app} {manifest} with {cli}');
    expect(say()).toBe(`Open the ${APP_NAME} ${MANIFEST} with ${COMMAND}`);
    setLanguage('vi');
    expect(say()).toBe(`Mở ${MANIFEST} của ${APP_NAME} bằng ${COMMAND}`);
  });

  it('the app pages take the name and the mark from one place', () => {
    expect(page).not.toMatch(named);
    const filled = fillPage(page, '');
    expect(filled).toContain(`<title>${APP_NAME}</title>`);
  });
});

describe('the app mark', () => {
  const drawn = (props: Parameters<typeof Mark>[0]) =>
    render(createElement(Mark, props)).container.querySelector('svg') as SVGElement;
  const stroke = (mark: SVGElement) =>
    mark.querySelector('[id$="stroke"]')?.getAttribute('d') ?? '';
  const tile = (mark: SVGElement) => mark.querySelector('rect');

  it('is a brush stroke on a rounded orange tile, with the heavier cut up to 20 px', () => {
    expect(stroke(drawn({ size: 32 }))).toMatch(/^M2\.945 6\.764 /);
    expect(stroke(drawn({ size: 21 }))).toMatch(/^M2\.945 6\.764 /);
    expect(stroke(drawn({ size: 20 }))).toMatch(/^M1\.673 7\.309 /);
    const rounded = Number(tile(drawn({}))?.getAttribute('rx'));
    expect(rounded).toBeCloseTo((32 * 186) / 824, 2);
  });

  it('the one-color version is only the stroke, in the color of the surrounding text', () => {
    const mono = drawn({ size: 32, mono: true });
    expect(tile(mono)).toBeNull();
    expect(mono.querySelector('[id$="stroke"]')).toHaveStyle({ fill: 'currentcolor' });
  });

  it('while waiting the stroke is written out through a mask, and at rest there is no mask', () => {
    const writing = drawn({ size: 56, writing: true });
    const mask = writing.querySelector('mask');
    expect(mask?.querySelector('[id$="net"]')).toHaveAttribute('pathLength', '1');
    expect(writing.querySelector('[id$="stroke"]')).toHaveAttribute('mask', `url(#${mask?.id})`);
    expect(drawn({ size: 56 }).querySelector('mask')).toBeNull();
  });

  it('screen readers skip it, and two marks side by side do not share ids', () => {
    expect(drawn({ size: 16 })).toHaveAttribute('aria-hidden', 'true');
    const two = createElement(
      'div',
      null,
      createElement(Mark, { writing: true }),
      createElement(Mark, { writing: true }),
    );
    const ids = [...render(two).container.querySelectorAll('[id]')].map(({ id }) => id);
    expect(new Set(ids).size).toBe(ids.length);
  });
});
