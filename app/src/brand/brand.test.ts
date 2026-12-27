import { tsxLanguage, typescriptLanguage } from '@codemirror/lang-javascript';
import { render } from '@testing-library/react';
import { createElement } from 'react';
import { afterEach, describe, expect, it } from 'vitest';
import { addEnglish, setLanguage, t } from '@/i18n';
import page from '../../index.html?raw';
import { fillPage } from './boot';
import { Mark } from './Mark';
import { APP_NAME, COMMAND, MANIFEST } from './name';

const sources = import.meta.glob<string>(
  ['/src/**/*.{ts,tsx}', '!/src/**/*.test.*', '!/src/brand/**', '!/src/engine/api.ts'],
  { query: '?raw', import: 'default', eager: true },
);

/** Tên dùng nội bộ: kiểu kéo thả, tên header, mã của định dạng. Người dùng không nhìn thấy. */
const INTERNAL = /^'(x-s1post[\w-]*|application\/x-s1post-[\w-]+|s1post )'$/;
/** Ở những file này chữ `'s1post'` đứng một mình là mã của một lựa chọn, không phải chữ để đọc. */
const IDS = ['/src/features/export/index.ts', '/src/features/settings/keyboards.ts'];

const named = new RegExp(APP_NAME, 'i');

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
      if (own === `'${APP_NAME}'` && IDS.includes(path)) return;
      found.push(`${path}: ${text}`);
    },
  });
  return found;
}

afterEach(() => setLanguage('vi'));

describe('tên app', () => {
  it('không viết thẳng trong chữ nào của giao diện', () => {
    expect(Object.entries(sources).flatMap(([path, source]) => written(path, source))).toEqual([]);
  });

  it('được t() tự điền ở cả hai ngôn ngữ', () => {
    addEnglish({ 'Mở {manifest} của {app} bằng {cli}': 'Open the {app} {manifest} with {cli}' });
    const say = () => t('Mở {manifest} của {app} bằng {cli}');
    expect(say()).toBe(`Mở ${MANIFEST} của ${APP_NAME} bằng ${COMMAND}`);
    setLanguage('en');
    expect(say()).toBe(`Open the ${APP_NAME} ${MANIFEST} with ${COMMAND}`);
  });

  it('trang của app lấy tên và dấu từ cùng một chỗ', () => {
    expect(page).not.toMatch(named);
    const filled = fillPage(page, '');
    expect(filled).toContain(`<title>${APP_NAME}</title>`);
  });
});

describe('dấu của app', () => {
  it('cỡ 16 px dùng bản nét dày, và trình đọc màn hình bỏ qua nó', () => {
    const stroke = (size: number) =>
      render(createElement(Mark, { size })).container.innerHTML.match(/stroke-width: ?([\d.]+);/g);
    expect(stroke(16)).not.toEqual(stroke(32));
    const { container } = render(createElement(Mark, { size: 16, mono: true }));
    expect(container.querySelector('svg')).toHaveAttribute('aria-hidden', 'true');
  });

  it('hai dấu cạnh nhau không trùng id', () => {
    const two = createElement('div', null, createElement(Mark), createElement(Mark));
    const ids = [...render(two).container.querySelectorAll('[id]')].map(({ id }) => id);
    expect(new Set(ids).size).toBe(ids.length);
  });
});
