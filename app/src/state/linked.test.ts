import { beforeEach, expect, test, vi } from 'vitest';
import type { Doc, LinkPart, RequestDoc } from '@/engine/api';
import * as toasts from '@/ui/toast';
import { fakeEngine } from '../../tests/engine';
import { fillWorld } from '../../tests/world';
import { blankCollection, blankField, blankRequest } from './blank';
import { docOf, editDoc } from './docs';
import { editOrigin, followAgain, follows, undecidedParts, writeHere } from './linked';
import { useTree } from './tree';

const origin = blankRequest({
  name: 'Gốc',
  url: 'https://a.test',
  headers: [blankField({ name: 'A' })],
});
const copy = (own: LinkPart[] = [], change: Partial<RequestDoc> = {}) => ({
  ...origin,
  ...change,
  link: { to: 'goc', own },
});
const request = (doc: RequestDoc): Doc => ({ kind: 'request', ...doc });

function open(own: LinkPart[] = [], change: Partial<RequestDoc> = {}) {
  fillWorld([
    { id: 'bo', doc: { kind: 'collection', ...blankCollection('API') } },
    { id: 'goc', doc: request(origin), parent: 'bo', open: true },
    { id: 'ban', doc: request(copy(own, change)), parent: 'bo', open: true },
  ]);
}

const ofCopy = () => docOf('ban')?.doc as RequestDoc;
const ofOrigin = () => docOf('goc')?.doc as RequestDoc;

let engine: ReturnType<typeof fakeEngine>;
let onDisk: Doc;
/** The version the engine merged from the edited text and the new file. */
let joined: Doc;
beforeEach(() => {
  vi.restoreAllMocks();
  onDisk = request(origin);
  engine = fakeEngine({
    'workspace.nodes': () => [],
    'item.read': () => ({ doc: onDisk, revision: '2' }) as never,
    'item.reconcile': () =>
      ({ doc: joined, conflicts: [], theirs: onDisk, revision: '2' }) as never,
  });
});

test('editing a part following the original makes that part separate, and has to ask', () => {
  open();
  editDoc<'request'>('ban', { headers: [] });
  expect(ofCopy().link?.own).toEqual(['headers']);
  expect(undecidedParts(docOf('ban'))).toEqual(['headers']);
});

test('typing then restoring follows the original again, with nothing to ask', () => {
  open();
  editDoc<'request'>('ban', { url: 'https://a.test/x' });
  editDoc<'request'>('ban', { url: 'https://a.test' });
  expect(ofCopy().link?.own).toEqual([]);
  expect(docOf('ban')?.dirty).toBe(false);
});

test('once chosen to edit separately it stops asking, even while the text still matches', () => {
  open();
  editDoc<'request'>('ban', { url: 'https://b.test' });
  writeHere('ban', ['address']);
  editDoc<'request'>('ban', { url: 'https://a.test' });
  expect(ofCopy().link?.own).toEqual(['address']);
  expect(undecidedParts(docOf('ban'))).toEqual([]);
});

test('renaming a linked copy does not ask', () => {
  open();
  editDoc<'request'>('ban', { name: 'Tên khác' });
  expect(ofCopy().link?.own).toEqual(['name']);
  expect(undecidedParts(docOf('ban'))).toEqual([]);
});

test('choosing to edit the original moves the text there, and here goes back', async () => {
  open();
  editDoc<'request'>('ban', { url: 'https://moi.test' });
  expect(await editOrigin('ban', ['address'])).toBe(true);
  expect(ofOrigin().url).toBe('https://moi.test');
  expect(docOf('goc')?.dirty).toBe(true);
  expect(ofCopy()).toMatchObject({ url: 'https://a.test', link: { own: [] } });
  expect(docOf('ban')?.dirty).toBe(false);
});

test('an original with other unsaved text in that part is not overwritten', async () => {
  open();
  editDoc<'request'>('goc', { url: 'https://dang-go.test' });
  editDoc<'request'>('ban', { url: 'https://moi.test' });
  expect(await editOrigin('ban', ['address'])).toBe(false);
  expect(ofOrigin().url).toBe('https://dang-go.test');
  expect(ofCopy().url).toBe('https://moi.test');
});

test('using the original again can be undone', async () => {
  open(['headers'], { headers: [blankField({ name: 'Riêng' })] });
  const undo = await followAgain('ban', ['headers']);
  expect(ofCopy()).toMatchObject({ headers: origin.headers, link: { own: [] } });
  undo();
  expect(ofCopy()).toMatchObject({ headers: [{ name: 'Riêng' }], link: { own: ['headers'] } });
  expect(docOf('ban')?.dirty).toBe(false);
});

test('an original changing while another part is edited just follows, without reporting an outside file edit', async () => {
  const told = vi.spyOn(toasts, 'toast');
  open();
  editDoc<'request'>('ban', { headers: [] });
  onDisk = request(copy([], { url: 'https://moi.test' }));
  joined = request(copy(['headers'], { url: 'https://moi.test', headers: [] }));
  engine.emit({ type: 'itemsChanged', added: [], changed: ['ban'], removed: [], moved: false });
  await vi.waitFor(() => expect(ofCopy().url).toBe('https://moi.test'));
  expect(ofCopy()).toMatchObject({ headers: [], link: { own: ['headers'] } });
  expect(docOf('ban')).toMatchObject({ dirty: true, outside: null });
  expect(told).not.toHaveBeenCalled();
});

test('someone editing a separately written part in the file is still reported as a merge', async () => {
  const told = vi.spyOn(toasts, 'toast');
  open(['address'], { url: 'https://rieng.test' });
  editDoc<'request'>('ban', { headers: [] });
  onDisk = request(copy(['address'], { url: 'https://nguoi-khac.test' }));
  joined = request(copy(['address', 'headers'], { url: 'https://nguoi-khac.test', headers: [] }));
  engine.emit({ type: 'itemsChanged', added: [], changed: ['ban'], removed: [], moved: false });
  await vi.waitFor(() => expect(ofCopy().url).toBe('https://nguoi-khac.test'));
  expect(told).toHaveBeenCalledOnce();
});

test('knows which request follows which, even through intermediates', () => {
  open();
  useTree.setState(({ nodes }) => {
    const link = (id: string, to: string) => ({
      [id]: { ...nodes[id], link: { to, lost: false } },
    });
    return { nodes: { ...nodes, ...link('ban', 'goc'), ...link('goc', 'ban') } as never };
  });
  expect(follows('ban', 'goc')).toBe(true);
  expect(follows('bo', 'goc')).toBe(false);
  // Two files following each other in a loop must still stop.
  expect(follows('ban', 'khac')).toBe(false);
});
