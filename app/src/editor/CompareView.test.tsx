import { EditorView } from '@codemirror/view';
import { render, screen } from '@testing-library/react';
import { createRef } from 'react';
import { expect, it } from 'vitest';
import { fillWorld } from '../../tests/world';
import { type CompareHandle, CompareView } from './CompareView';

it("long identical stretches are folded and announced in the app's language", () => {
  fillWorld();
  const same = Array.from({ length: 30 }, (_, index) => `k${index}: 1`).join('\n');
  render(
    <CompareView
      left={{ title: 'Bản của tôi', text: `${same}\nurl: a` }}
      right={{ title: 'Bản trong file', text: `${same}\nurl: b` }}
    />,
  );
  expect(screen.getAllByText('27 unchanged lines')).toHaveLength(2);
});

it('the same words drawn again keep the view, and where it was scrolled to', () => {
  fillWorld();
  const view = (text: string) => (
    <CompareView left={{ title: 'Trái', text: 'a: 1' }} right={{ title: 'Phải', text }} />
  );
  const { rerender } = render(view('a: 2'));
  const before = screen.getByRole('textbox', { name: 'Phải' });
  rerender(view('a: 2'));
  expect(screen.getByRole('textbox', { name: 'Phải' })).toBe(before);
  rerender(view('a: 3'));
  expect(screen.getByRole('textbox', { name: 'Phải' })).toHaveTextContent('a: 3');
});

it('one column: the old and new lines sit in the same pane', () => {
  fillWorld();
  render(
    <CompareView
      layout="lines"
      left={{ title: 'Trái', text: 'a: 1\nb: 2' }}
      right={{ title: 'Phải', text: 'a: 1\nb: 3' }}
    />,
  );
  expect(screen.getAllByRole('textbox')).toHaveLength(1);
  expect(screen.getByRole('region', { name: 'Compare versions' })).toHaveTextContent('b: 2');
  expect(screen.getByRole('textbox', { name: 'Phải' })).toHaveTextContent('b: 3');
});

it('going to the next difference wraps around, and jumps over skipped places', () => {
  fillWorld();
  const ref = createRef<CompareHandle>();
  const text = (a: number, b: number, c: number) => `a: ${a}\nx: 0\nb: ${b}\ny: 0\nc: ${c}`;
  const { container } = render(
    <CompareView
      ref={ref}
      left={{ title: 'Trái', text: text(1, 1, 1), skipped: [[3, 3]] }}
      right={{ title: 'Phải', text: text(2, 2, 2), skipped: [[3, 3]] }}
    />,
  );
  expect(container.querySelectorAll('.cm-skippedLine')).toHaveLength(2);
  const line = () => {
    const editor = EditorView.findFromDOM(screen.getByRole('textbox', { name: 'Phải' }));
    return editor?.state.doc.lineAt(editor.state.selection.main.head).text;
  };
  const steps = ([1, 1, 1, -1] as const).map((by) => {
    ref.current?.step(by);
    return line();
  });
  expect(steps).toEqual(['a: 2', 'c: 2', 'a: 2', 'c: 2']);
  ref.current?.goTo(3, null);
  expect(line()).toBe('b: 2');
});
