import { EditorView } from '@codemirror/view';
import { render, screen } from '@testing-library/react';
import { createRef } from 'react';
import { expect, it } from 'vitest';
import { fillWorld } from '../../tests/world';
import { type CompareHandle, CompareView } from './CompareView';

it('đoạn dài giống nhau được gập lại và nói bằng tiếng của app', () => {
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

it('một cột: dòng cũ và dòng mới nằm cùng một khung', () => {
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

it('đi tới chỗ khác kế tiếp thì vòng lại từ đầu, và nhảy qua chỗ được bỏ qua', () => {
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
