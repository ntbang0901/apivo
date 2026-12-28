import { tsxLanguage, typescriptLanguage } from '@codemirror/lang-javascript';
import { render } from '@testing-library/react';
import { createElement } from 'react';
import { afterEach, describe, expect, it } from 'vitest';
import { addVietnamese, setLanguage, t } from '@/i18n';
import core from '../../../crates/core/src/lib.rs?raw';
import page from '../../index.html?raw';
import window from '../../src-tauri/tauri.conf.json?raw';
import { fillPage } from './boot';
import { Mark } from './Mark';
import { APP_NAME, COMMAND, MANIFEST } from './name';

const sources = import.meta.glob<string>(
  ['/src/**/*.{ts,tsx}', '!/src/**/*.test.*', '!/src/brand/**', '!/src/engine/api.ts'],
  { query: '?raw', import: 'default', eager: true },
);

/** Tên dùng nội bộ: kiểu kéo thả, tên header, khóa nhớ, mã của định dạng. Người dùng không nhìn thấy. */
const INTERNAL = /^'(x-s1post[\w-]*|application\/x-s1post-[\w-]+|s1post |s1post\.theme)'$/;
/** Ở những file này chữ `'s1post'` đứng một mình là mã của một lựa chọn, không phải chữ để đọc. */
const IDS = ['/src/features/export/index.ts', '/src/features/settings/keyboards.ts'];

/** Tên cũ vẫn là tên lệnh, link và file, nên chữ viết thẳng của nó cũng phải bắt. */
const named = new RegExp(`${APP_NAME}|${COMMAND}`, 'i');

function written(path: string, source: string): string[] {
  // Phân tích cú pháp mọi file thì lâu, mà file không nhắc tên thì chẳng có gì để tìm.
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

describe('tên app', () => {
  it('là apivo, còn lệnh và link giữ tên mà phần ruột đang dùng', () => {
    expect([APP_NAME, COMMAND, MANIFEST]).toEqual(['apivo', 's1post', 's1post.yaml']);
  });

  it('cửa sổ, tên gói app và câu do phần ruột viết dùng đúng tên đó', () => {
    const { productName, app } = JSON.parse(window);
    expect([productName, app.windows[0].title]).toEqual([APP_NAME, APP_NAME]);
    expect(core).toContain(`pub const APP_NAME: &str = "${APP_NAME}";`);
  });

  it('không viết thẳng trong chữ nào của giao diện', () => {
    expect(Object.entries(sources).flatMap(([path, source]) => written(path, source))).toEqual([]);
  });

  it('được t() tự điền ở cả hai ngôn ngữ', () => {
    addVietnamese({ 'Open the {app} {manifest} with {cli}': 'Mở {manifest} của {app} bằng {cli}' });
    const say = () => t('Open the {app} {manifest} with {cli}');
    expect(say()).toBe(`Open the ${APP_NAME} ${MANIFEST} with ${COMMAND}`);
    setLanguage('vi');
    expect(say()).toBe(`Mở ${MANIFEST} của ${APP_NAME} bằng ${COMMAND}`);
  });

  it('trang của app lấy tên và dấu từ cùng một chỗ', () => {
    expect(page).not.toMatch(named);
    const filled = fillPage(page, '');
    expect(filled).toContain(`<title>${APP_NAME}</title>`);
  });
});

describe('dấu của app', () => {
  const drawn = (props: Parameters<typeof Mark>[0]) =>
    render(createElement(Mark, props)).container.querySelector('svg') as SVGElement;
  const stroke = (mark: SVGElement) =>
    mark.querySelector('[id$="stroke"]')?.getAttribute('d') ?? '';
  const tile = (mark: SVGElement) => mark.querySelector('rect');

  it('là nét cọ trên ô cam bo góc, cỡ tới 20 px dùng bản nét dày', () => {
    expect(stroke(drawn({ size: 32 }))).toMatch(/^M2\.945 6\.764 /);
    expect(stroke(drawn({ size: 21 }))).toMatch(/^M2\.945 6\.764 /);
    expect(stroke(drawn({ size: 20 }))).toMatch(/^M1\.673 7\.309 /);
    const rounded = Number(tile(drawn({}))?.getAttribute('rx'));
    expect(rounded).toBeCloseTo((32 * 186) / 824, 2);
  });

  it('bản một màu chỉ có nét, theo màu chữ xung quanh', () => {
    const mono = drawn({ size: 32, mono: true });
    expect(tile(mono)).toBeNull();
    expect(mono.querySelector('[id$="stroke"]')).toHaveStyle({ fill: 'currentcolor' });
  });

  it('lúc chờ thì nét được viết ra qua mặt nạ, đứng yên thì không có mặt nạ', () => {
    const writing = drawn({ size: 56, writing: true });
    const mask = writing.querySelector('mask');
    expect(mask?.querySelector('[id$="net"]')).toHaveAttribute('pathLength', '1');
    expect(writing.querySelector('[id$="stroke"]')).toHaveAttribute('mask', `url(#${mask?.id})`);
    expect(drawn({ size: 56 }).querySelector('mask')).toBeNull();
  });

  it('trình đọc màn hình bỏ qua nó, và hai dấu cạnh nhau không trùng id', () => {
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
