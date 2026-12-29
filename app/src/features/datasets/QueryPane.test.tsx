import { EditorView } from '@codemirror/view';
import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import type { DatasetDoc } from '@/engine/api';
import { register } from '@/shell/registry';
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

register({
  id: 'test',
  commands: [{ id: 'file.save', title: () => 'Lưu', shortcut: 'Mod+S', run: () => {} }],
});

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
  EditorView.findFromDOM(await screen.findByRole('textbox', { name: 'SQL query' })) as EditorView;
const typed = async () => (await editor()).state.doc.toString();
const open = (name: string) => userEvent.click(screen.getByRole('button', { name }));

test('the unsaved query is remembered and stays listed while viewing other parts', async () => {
  const engine = start();
  await open('New SQL query');
  const view = await editor();
  act(() => view.dispatch({ changes: { from: 0, insert: 'SELECT dở' } }));
  await vi.waitFor(() =>
    expect(engine.paramsOf('state.set')).toContainEqual(
      expect.objectContaining({ value: 'SELECT dở' }),
    ),
  );

  await open('Huế');
  expect(await typed()).toBe('SELECT 1');
  await open('Unsaved query');

  expect(await typed()).toBe('SELECT dở');
});

test('the save key on an unsaved query asks for a view name, on a view it saves the dataset', async () => {
  start();
  act(() => writeDraft('d1', 'SELECT 2'));
  act(() => pick('d1', { kind: 'draft' }));
  (await editor()).focus();
  await userEvent.keyboard('{Control>}s{/Control}');
  expect(await screen.findByRole('dialog', { name: 'Save as new view' })).toBeInTheDocument();
  await open('Cancel');

  await open('Huế');
  (await editor()).focus();
  await userEvent.keyboard('{Control>}s{/Control}');
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
});

test('pressing Write SQL while a query is half written asks before replacing it', async () => {
  start();
  act(() => writeDraft('d1', 'SELECT dở'));
  act(() => pick('d1', { kind: 'source', id: 's1' }));

  await open('Write SQL');
  await screen.findByText('Replace the unsaved query?');
  await open('Cancel');
  await open('Unsaved query');
  expect(await typed()).toBe('SELECT dở');

  await open('khach');
  await open('Write SQL');
  await open('Replace');
  expect(await typed()).toBe('SELECT * FROM khach\nLIMIT 100');
});

test('renaming and removing a part works from the button beside its name', async () => {
  const engine = start();
  await open('More actions for khach');
  expect(await screen.findByRole('menuitem', { name: 'Rename…' })).toBeInTheDocument();
  await userEvent.keyboard('{Escape}');

  await open('More actions for Huế');
  await userEvent.click(await screen.findByRole('menuitem', { name: 'Remove view' }));

  await vi.waitFor(() => expect(engine.paramsOf('dataset.usage')).toHaveLength(1));
  expect(docOf('d1')).toBeDefined();
});
