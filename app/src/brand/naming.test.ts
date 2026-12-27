import { render } from '@testing-library/react';
import { createElement, StrictMode } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { fillPage } from './boot';
import { buildShapes } from './makeNaming';
import { HOLD, MORPH, NameToMark } from './NameToMark';
import { SHAPES } from './namingShapes';

const part = (stage: ParentNode, name: string) =>
  stage.querySelector<SVGElement>(`[data-part="${name}"]`) as SVGElement;
const isShown = (stage: ParentNode, name: string) =>
  part(stage, name).getAttribute('display') !== 'none';

function stillness(wanted: boolean) {
  window.matchMedia = vi.fn(() => ({ matches: wanted }) as MediaQueryList);
}

function drawn(props: Parameters<typeof NameToMark>[0] = {}) {
  const view = render(createElement(NameToMark, props), { wrapper: StrictMode });
  return view.container.querySelector('svg') as SVGElement;
}

beforeEach(() => {
  vi.useFakeTimers();
  stillness(false);
});
afterEach(() => vi.useRealTimers());

describe('tên biến thành dấu', () => {
  it('đứng ở tên một lúc, rồi thành dấu trong khoảng một giây', () => {
    const stage = drawn();
    const before = part(stage, 'v').getAttribute('d');
    expect([isShown(stage, 'moving'), isShown(stage, 'landed')]).toEqual([true, false]);
    vi.advanceTimersByTime(HOLD);
    expect(part(stage, 'v').getAttribute('d')).toBe(before);
    vi.advanceTimersByTime(MORPH / 2);
    expect(part(stage, 'v').getAttribute('d')).not.toBe(before);
    expect(Number(part(stage, 'a').getAttribute('opacity'))).toBeLessThan(1);
    vi.advanceTimersByTime(MORPH);
    expect([isShown(stage, 'moving'), isShown(stage, 'landed')]).toEqual([false, true]);
  });

  it('người muốn giảm chuyển động thì thấy thẳng dấu', () => {
    stillness(true);
    const stage = drawn();
    expect([isShown(stage, 'moving'), isShown(stage, 'landed')]).toEqual([false, true]);
  });

  it('đã xem rồi thì đứng yên ở dấu', () => {
    const stage = drawn({ settled: true });
    vi.advanceTimersByTime(HOLD + MORPH);
    expect([isShown(stage, 'moving'), isShown(stage, 'landed')]).toEqual([false, true]);
  });

  it('trình đọc màn hình bỏ qua, vì cạnh đó đã có chữ', () => {
    expect(drawn()).toHaveAttribute('aria-hidden', 'true');
  });

  it('khung đầu tiên của trang là tên, và chỉ đọc tên một lần', () => {
    const page = new DOMParser().parseFromString(
      fillPage('<body><!--boot--></body>', ''),
      'text/html',
    );
    const stage = page.querySelector('#boot svg') as SVGElement;
    // Trang phân tích riêng không có cửa sổ, nên các phép so của jest-dom không nhận phần tử của nó.
    expect([stage.getAttribute('role'), stage.getAttribute('aria-label')]).toEqual([
      'img',
      'apivo',
    ]);
    expect([isShown(stage, 'moving'), isShown(stage, 'landed')]).toEqual([true, false]);
    expect(page.body.textContent?.trim()).toBe('');
  });

  it('đường nét tính sẵn khớp với dấu và chữ đang dùng', () => {
    expect(SHAPES).toEqual(buildShapes());
  });
});
