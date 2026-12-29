import { afterEach, expect, test, vi } from 'vitest';
import { keepScroll } from './keepScroll';

afterEach(() => vi.unstubAllGlobals());

test('a pane showing again reports a scroll, even when the position is already right', () => {
  let shown: (entries: { target: Element }[]) => void = () => {};
  vi.stubGlobal(
    'ResizeObserver',
    class {
      constructor(callback: typeof shown) {
        shown = callback;
      }
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
  const area = document.body.appendChild(document.createElement('div'));
  const list = area.appendChild(document.createElement('div'));
  const stop = keepScroll(area);
  list.scrollTop = 40;
  list.dispatchEvent(new Event('scroll'));

  // WebKit sometimes resets a scroll position without saying, after a virtual list has read 0.
  const heard = vi.fn(() => list.scrollTop);
  list.addEventListener('scroll', heard);
  shown([{ target: list }]);

  expect(heard).toHaveReturnedWith(40);

  list.scrollTop = 0;
  shown([{ target: list }]);
  expect(list.scrollTop).toBe(40);

  // Just scrolled somewhere new and the event has not arrived.
  list.scrollTop = 900;
  shown([{ target: list }]);
  expect(list.scrollTop).toBe(900);
  stop();
  area.remove();
});
