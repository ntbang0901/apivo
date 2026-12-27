import { afterEach, expect, test, vi } from 'vitest';
import { keepScroll } from './keepScroll';

afterEach(() => vi.unstubAllGlobals());

test('khung hiện lại thì báo cuộn, cả khi chỗ cuộn đã đúng sẵn', () => {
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

  // WebKit có lúc tự đặt lại chỗ cuộn mà không báo gì, sau khi danh sách ảo đã đọc số 0.
  const heard = vi.fn(() => list.scrollTop);
  list.addEventListener('scroll', heard);
  shown([{ target: list }]);

  expect(heard).toHaveReturnedWith(40);

  list.scrollTop = 0;
  shown([{ target: list }]);
  expect(list.scrollTop).toBe(40);

  // Vừa cuộn tới chỗ mới mà tin báo chưa tới.
  list.scrollTop = 900;
  shown([{ target: list }]);
  expect(list.scrollTop).toBe(900);
  stop();
  area.remove();
});
