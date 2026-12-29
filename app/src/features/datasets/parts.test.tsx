import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';
import type { DatasetDoc } from '@/engine/api';
import { docOf, editDoc } from '@/state/docs';
import { fillMemory } from '@/state/memory';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { undoLast } from '../parts/undo';
import { removeDataset, removePart, renamePart, saveView } from './parts';
import { draftOf, writeDraft } from './state';

type Dataset = DatasetDoc & { kind: 'dataset' };

const start: Dataset = {
  kind: 'dataset',
  name: 'Khách',
  description: '',
  sources: [{ id: 's1', name: 'khach', kind: 'file', path: 'khach.csv' }],
  views: [
    { id: 'v1', name: 'Huế', description: '', query: 'SELECT 1 FROM khach' },
    { id: 'v2', name: 'Hà Nội', description: '', query: 'SELECT 2 FROM khach' },
  ],
};

let file: Dataset;
let engine: ReturnType<typeof fakeEngine>;
const draft = () => docOf('d1')?.doc as Dataset;
const query = (doc: Dataset, view: string) => doc.views.find(({ id }) => id === view)?.query;
const type = (view: string, text: string) =>
  editDoc<'dataset'>('d1', ({ views }) => ({
    views: views.map((one) => (one.id === view ? { ...one, query: text } : one)),
  }));

beforeEach(() => {
  file = start;
  let revision = 1;
  engine = fakeEngine({
    'item.read': () => ({ doc: file, revision: String(revision) }) as never,
    'item.save': ({ doc }) => {
      file = doc as Dataset;
      revision += 1;
      return { revision: String(revision) } as never;
    },
    'item.remove': () => ({ trash: [], detached: 0 }),
    'dataset.usage': () => ({ views: [], runs: [] }),
    'dataset.renameSource': ({ doc, name }) => ({
      ...doc,
      views: doc.views.map((view) => ({ ...view, query: view.query.replace('khach', name) })),
    }),
  });
  fillMemory({ app: {}, workspace: {} });
  fillWorld([{ id: 'd1', doc: start, open: true }]);
});

test("renaming a view does not write another view's half-written query", async () => {
  type('v2', 'SELECT dở');

  await renamePart('d1', 'view', 'v1', 'Cố đô');

  expect(file.views.map(({ name }) => name)).toEqual(['Cố đô', 'Hà Nội']);
  expect(query(file, 'v2')).toBe('SELECT 2 FROM khach');
  expect(query(draft(), 'v2')).toBe('SELECT dở');
  expect(docOf('d1')?.dirty).toBe(true);
});

test('renaming a source updates queries both in the file and half written', async () => {
  type('v2', 'SELECT dở FROM khach');

  await renamePart('d1', 'source', 's1', 'nguoi');

  expect(file.sources[0]?.name).toBe('nguoi');
  expect(query(file, 'v2')).toBe('SELECT 2 FROM nguoi');
  expect(query(draft(), 'v2')).toBe('SELECT dở FROM nguoi');
});

test("saving an edited query as a new view returns the old view to the file's version", async () => {
  type('v1', 'SELECT mới');

  await saveView('d1', 'Bản mới', 'SELECT mới', { kind: 'view', id: 'v1' });

  expect(file.views.map(({ query }) => query)).toEqual([
    'SELECT 1 FROM khach',
    'SELECT 2 FROM khach',
    'SELECT mới',
  ]);
  expect(docOf('d1')?.dirty).toBe(false);
});

test('an unsaved query that becomes a view leaves the unsaved slot', async () => {
  writeDraft('d1', 'SELECT 3');

  await saveView('d1', 'Ba', 'SELECT 3', { kind: 'draft' });

  expect(draftOf('d1')).toBe('');
});

test('undoing a removed view restores its place and half-written text, and keeps views added since', async () => {
  type('v1', 'SELECT dở');
  await removePart('d1', 'view', 'v1');
  expect(file.views.map(({ id }) => id)).toEqual(['v2']);
  await saveView('d1', 'Thêm sau', 'SELECT 3', { kind: 'draft' });

  await undoLast();

  expect(file.views.map(({ name }) => name)).toEqual(['Huế', 'Hà Nội', 'Thêm sau']);
  expect(query(file, 'v1')).toBe('SELECT 1 FROM khach');
  expect(query(draft(), 'v1')).toBe('SELECT dở');
});

test('deleting a dataset used by a saved run lists it and asks first', async () => {
  engine = fakeEngine({ 'dataset.usage': () => ({ views: [], runs: ['Kho / Hằng đêm'] }) });
  render(
    <>
      <DialogHost onBroken={() => {}} />
      <ToastHost />
    </>,
  );

  const work = removeDataset('d1');

  expect(await screen.findByText(/Kho \/ Hằng đêm/)).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
  await work;
  expect(engine.paramsOf('item.remove')).toHaveLength(0);
});
