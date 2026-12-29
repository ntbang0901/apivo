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

/** Rebuilds the filter pane of a tab, as when the tab is removed from the page and reopened. */
const filter = (id: string, of = '') => renderHook(() => useHeld('lọc', '', of), inTab(id)).result;

beforeEach(() => {
  open();
  open('a', 'b');
});

test('a value survives the tab being rebuilt, and each tab has its own', () => {
  const first = filter('a');
  act(() => first.current[1]('đơn hàng 🐉'));
  act(() => first.current[1]((old) => `${old}!`));

  expect(filter('a').current[0]).toBe('đơn hàng 🐉!');
  expect(filter('b').current[0]).toBe('');
});

test('it starts again when what it is about changes', () => {
  const first = filter('a', 'response 1');
  act(() => first.current[1]('tên'));

  expect(filter('a', 'response 2').current[0]).toBe('');
  expect(filter('a', 'response 1').current[0]).toBe('tên');
});

test('closing a tab drops it, and other tabs lose nothing', () => {
  const [a, b] = [filter('a'), filter('b')];
  act(() => a.current[1]('một'));
  act(() => b.current[1]('hai'));

  open('b');
  open('a', 'b');

  expect(filter('a').current[0]).toBe('');
  expect(filter('b').current[0]).toBe('hai');
});

test('outside a tab it behaves like plain useState', async () => {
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

/** jsdom has no real panes, so the test says how tall the pane is and how far it scrolls. */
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

test('a rebuilt pane returns to its scroll position and does not forget it on a zero while hidden', () => {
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

test('late content is waited for before scrolling, and a user who scrolled first is left alone', async () => {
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
