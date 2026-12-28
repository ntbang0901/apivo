import { render, renderHook, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { act, type ReactNode } from 'react';
import { beforeEach, expect, test } from 'vitest';
import { HeldIn, useHeld, useHeldScroll } from './held';
import { type TabData, useTabs } from './tabStore';

const item = (id: string): TabData => ({ type: 'item', id });

function open(...ids: string[]) {
  const tabs = ids.map((id) => ({ id: `item:${id}`, data: item(id) }));
  useTabs.setState({ model: { version: 1, root: { type: 'tabset', id: 'main', tabs } } });
}

const inTab = (id: string) => ({
  wrapper: ({ children }: { children: ReactNode }) => <HeldIn value={item(id)}>{children}</HeldIn>,
});

/** Dựng lại khung lọc ở một tab, như khi tab được gỡ khỏi trang rồi mở lại. */
const filter = (id: string, of = '') => renderHook(() => useHeld('lọc', '', of), inTab(id)).result;

beforeEach(() => {
  open();
  open('a', 'b');
});

test('giá trị còn nguyên khi tab dựng lại, và riêng cho từng tab', () => {
  const first = filter('a');
  act(() => first.current[1]('đơn hàng 🐉'));
  act(() => first.current[1]((old) => `${old}!`));

  expect(filter('a').current[0]).toBe('đơn hàng 🐉!');
  expect(filter('b').current[0]).toBe('');
});

test('thứ được nói tới đổi rồi thì bắt đầu lại', () => {
  const first = filter('a', 'response 1');
  act(() => first.current[1]('tên'));

  expect(filter('a', 'response 2').current[0]).toBe('');
  expect(filter('a', 'response 1').current[0]).toBe('tên');
});

test('đóng tab thì bỏ, tab khác không mất gì', () => {
  const [a, b] = [filter('a'), filter('b')];
  act(() => a.current[1]('một'));
  act(() => b.current[1]('hai'));

  open('b');
  open('a', 'b');

  expect(filter('a').current[0]).toBe('');
  expect(filter('b').current[0]).toBe('hai');
});

test('ngoài tab thì như useState thường', async () => {
  function Field() {
    const [text, setText] = useHeld('ô', '');
    return <input aria-label="ô" value={text} onChange={(event) => setText(event.target.value)} />;
  }
  const { unmount } = render(<Field />);
  await userEvent.type(screen.getByLabelText('ô'), 'chữ');
  expect(screen.getByLabelText('ô')).toHaveValue('chữ');

  unmount();
  render(<Field />);
  expect(screen.getByLabelText('ô')).toHaveValue('');
});

/** jsdom không có khung thật, nên tự cho biết khung cao bao nhiêu và cuộn được tới đâu. */
function box(height: number, most: number) {
  const element = document.createElement('div');
  let top = 0;
  Object.defineProperty(element, 'clientHeight', { configurable: true, get: () => height });
  Object.defineProperty(element, 'scrollTop', {
    get: () => top,
    set: (next: number) => {
      top = Math.min(next, most);
    },
  });
  return element;
}

function attached(id: string, element: HTMLElement) {
  const { result } = renderHook(() => useHeldScroll('danh sách'), inTab(id));
  const stop = result.current(element) as () => void;
  return stop;
}

test('khung dựng lại thì về chỗ đang cuộn, lúc khuất báo 0 cũng không quên', () => {
  const first = box(300, 5000);
  const stop = attached('a', first);
  first.scrollTop = 420;
  first.dispatchEvent(new Event('scroll'));
  Object.defineProperty(first, 'clientHeight', { get: () => 0 });
  stop();

  const hidden = box(0, 5000);
  attached('a', hidden)();
  hidden.dispatchEvent(new Event('scroll'));

  const back = box(300, 5000);
  attached('a', back)();
  expect(back.scrollTop).toBe(420);
});

test('nội dung về trễ thì đợi đủ dài mới cuộn, người dùng tự cuộn trước thì thôi', async () => {
  const first = box(300, 5000);
  const stop = attached('a', first);
  first.scrollTop = 420;
  first.dispatchEvent(new Event('scroll'));
  stop();

  let most = 0;
  let top = 0;
  const late = document.createElement('div');
  Object.defineProperty(late, 'clientHeight', { get: () => 300 });
  Object.defineProperty(late, 'scrollTop', {
    get: () => top,
    set: (next: number) => {
      top = Math.min(next, most);
    },
  });
  const fill = async () => {
    most = 5000;
    late.append('chữ vừa về');
    await Promise.resolve();
  };
  const leave = attached('a', late);
  expect(top).toBe(0);
  await fill();
  expect(top).toBe(420);
  leave();

  most = 0;
  top = 0;
  const again = attached('a', late);
  top = 50;
  await fill();
  expect(top).toBe(50);
  again();
});
