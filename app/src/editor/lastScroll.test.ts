import { StateEffect } from '@codemirror/state';
import { EditorView } from '@codemirror/view';
import { afterEach, expect, test, vi } from 'vitest';
import { lastScroll } from './lastScroll';

const views: EditorView[] = [];
afterEach(() => {
  for (const view of views.splice(0)) view.destroy();
});

test('khung đang khuất thì lấy chỗ cuộn nhớ từ trước, không lấy số 0 của nó', () => {
  const spot = StateEffect.define<string>();
  const before = spot.of('trước');
  const scrolled = lastScroll(before);
  const view = new EditorView({ extensions: [scrolled.extension], parent: document.body });
  views.push(view);
  const height = vi.spyOn(view.scrollDOM, 'clientHeight', 'get').mockReturnValue(0);
  vi.spyOn(view, 'scrollSnapshot').mockReturnValue(spot.of('giờ') as never);
  expect(scrolled.of(view)).toBe(before);
  height.mockReturnValue(100);
  expect(scrolled.of(view)).not.toBe(before);
});
