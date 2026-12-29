import { EditorView } from '@codemirror/view';
import { expect, test } from 'vitest';
import { discard } from './discard';

test('khung chữ đã gỡ không còn cầm chữ, kể cả khi còn ai đó giữ phần tử của nó', () => {
  const parent = document.body.appendChild(document.createElement('div'));
  const view = new EditorView({ parent, doc: 'Đơn hàng 🧾\n'.repeat(1000) });
  const dom = view.contentDOM;
  discard(view);
  expect(parent.childElementCount).toBe(0);
  expect(EditorView.findFromDOM(dom)?.state.doc.length ?? 0).toBe(0);
  expect(view.state.doc.length).toBe(0);
  expect(dom.textContent).toBe('');
});
