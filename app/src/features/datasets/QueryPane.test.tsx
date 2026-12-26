import { EditorView } from '@codemirror/view';
import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import type { DatasetDoc } from '@/engine/api';
import { docOf } from '@/state/docs';
import { fillMemory } from '@/state/memory';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { DatasetEditor } from './DatasetEditor';
import { pick, writeDraft } from './state';

const doc: DatasetDoc & { kind: 'dataset' } = {
  kind: 'dataset',
  name: 'Khách',
  description: '',
  sources: [{ id: 's1', name: 'khach', kind: 'file', path: 'khach.csv' }],
  views: [{ id: 'v1', name: 'Huế', description: '', query: 'SELECT 1' }],
};

function start() {
  const engine = fakeEngine();
  fillMemory({ app: {}, workspace: {} });
  fillWorld([{ id: 'd1', doc, open: true }]);
  render(
    <>
      <DatasetEditor id="d1" />
      <DialogHost onBroken={() => {}} />
    </>,
  );
  return engine;
}

const editor = async () =>
  EditorView.findFromDOM(await screen.findByRole('textbox', { name: 'Câu SQL' })) as EditorView;
const typed = async () => (await editor()).state.doc.toString();
const open = (name: string) => userEvent.click(screen.getByRole('button', { name }));

test('câu chưa lưu được nhớ lại, và vẫn nằm trong danh sách khi xem phần khác', async () => {
  const engine = start();
  await open('Câu SQL mới');
  const view = await editor();
  act(() => view.dispatch({ changes: { from: 0, insert: 'SELECT dở' } }));
  await vi.waitFor(() =>
    expect(engine.paramsOf('state.set')).toContainEqual(
      expect.objectContaining({ value: 'SELECT dở' }),
    ),
  );

  await open('Huế');
  expect(await typed()).toBe('SELECT 1');
  await open('Câu chưa lưu');

  expect(await typed()).toBe('SELECT dở');
});

test('bấm Viết SQL khi còn câu viết dở thì hỏi trước khi thay', async () => {
  start();
  act(() => writeDraft('d1', 'SELECT dở'));
  act(() => pick('d1', { kind: 'source', id: 's1' }));

  await open('Viết SQL');
  await screen.findByText('Thay câu chưa lưu?');
  await open('Hủy');
  await open('Câu chưa lưu');
  expect(await typed()).toBe('SELECT dở');

  await open('khach');
  await open('Viết SQL');
  await open('Thay câu');
  expect(await typed()).toBe('SELECT * FROM khach\nLIMIT 100');
});

test('đổi tên và bỏ một phần làm được từ nút cạnh tên nó', async () => {
  const engine = start();
  await open('Việc khác với khach');
  expect(await screen.findByRole('menuitem', { name: 'Đổi tên…' })).toBeInTheDocument();
  await userEvent.keyboard('{Escape}');

  await open('Việc khác với Huế');
  await userEvent.click(await screen.findByRole('menuitem', { name: 'Bỏ view' }));

  await vi.waitFor(() => expect(engine.paramsOf('dataset.usage')).toHaveLength(1));
  expect(docOf('d1')).toBeDefined();
});
