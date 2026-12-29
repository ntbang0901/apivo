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

describe('the name turns into the mark', () => {
  it('it stays on the name for a moment, then becomes the mark in about a second', () => {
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

  it('people who prefer reduced motion see the mark at once', () => {
    stillness(true);
    const stage = drawn();
    expect([isShown(stage, 'moving'), isShown(stage, 'landed')]).toEqual([false, true]);
  });

  it('once seen it stays on the mark', () => {
    const stage = drawn({ settled: true });
    vi.advanceTimersByTime(HOLD + MORPH);
    expect([isShown(stage, 'moving'), isShown(stage, 'landed')]).toEqual([false, true]);
  });

  it('screen readers skip it, because there is text beside it', () => {
    expect(drawn()).toHaveAttribute('aria-hidden', 'true');
  });

  it('the first frame of the page is the name, and the name is read only once', () => {
    const page = new DOMParser().parseFromString(
      fillPage('<body><!--boot--></body>', ''),
      'text/html',
    );
    const stage = page.querySelector('#boot svg') as SVGElement;
    // A separately parsed document has no window, so jest-dom matchers do not accept its elements.
    expect([stage.getAttribute('role'), stage.getAttribute('aria-label')]).toEqual([
      'img',
      'apivo',
    ]);
    expect([isShown(stage, 'moving'), isShown(stage, 'landed')]).toEqual([true, false]);
    expect(page.body.textContent?.trim()).toBe('');
  });

  it('the precomputed outlines match the mark and letters in use', () => {
    expect(SHAPES).toEqual(buildShapes());
  });
});
