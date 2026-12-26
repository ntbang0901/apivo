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
/** Bản mà phần ruột ghép được từ chữ đang sửa và file mới. */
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

test('sửa vào phần đang theo gốc thì phần đó thành viết riêng, và phải hỏi', () => {
  open();
  editDoc<'request'>('ban', { headers: [] });
  expect(ofCopy().link?.own).toEqual(['headers']);
  expect(undecidedParts(docOf('ban'))).toEqual(['headers']);
});

test('gõ rồi xóa về như cũ thì lại theo gốc, không còn gì để hỏi', () => {
  open();
  editDoc<'request'>('ban', { url: 'https://a.test/x' });
  editDoc<'request'>('ban', { url: 'https://a.test' });
  expect(ofCopy().link?.own).toEqual([]);
  expect(docOf('ban')?.dirty).toBe(false);
});

test('đã chọn sửa riêng thì thôi hỏi, kể cả khi chữ còn giống gốc', () => {
  open();
  editDoc<'request'>('ban', { url: 'https://b.test' });
  writeHere('ban', ['address']);
  editDoc<'request'>('ban', { url: 'https://a.test' });
  expect(ofCopy().link?.own).toEqual(['address']);
  expect(undecidedParts(docOf('ban'))).toEqual([]);
});

test('đổi tên bản liên kết thì không hỏi', () => {
  open();
  editDoc<'request'>('ban', { name: 'Tên khác' });
  expect(ofCopy().link?.own).toEqual(['name']);
  expect(undecidedParts(docOf('ban'))).toEqual([]);
});

test('chọn sửa bản gốc thì chữ sang bản gốc, ở đây về như cũ', async () => {
  open();
  editDoc<'request'>('ban', { url: 'https://moi.test' });
  expect(await editOrigin('ban', ['address'])).toBe(true);
  expect(ofOrigin().url).toBe('https://moi.test');
  expect(docOf('goc')?.dirty).toBe(true);
  expect(ofCopy()).toMatchObject({ url: 'https://a.test', link: { own: [] } });
  expect(docOf('ban')?.dirty).toBe(false);
});

test('bản gốc đang có chữ khác chưa lưu ở phần đó thì không ghi đè', async () => {
  open();
  editDoc<'request'>('goc', { url: 'https://dang-go.test' });
  editDoc<'request'>('ban', { url: 'https://moi.test' });
  expect(await editOrigin('ban', ['address'])).toBe(false);
  expect(ofOrigin().url).toBe('https://dang-go.test');
  expect(ofCopy().url).toBe('https://moi.test');
});

test('dùng lại bản gốc thì hoàn tác được', async () => {
  open(['headers'], { headers: [blankField({ name: 'Riêng' })] });
  const undo = await followAgain('ban', ['headers']);
  expect(ofCopy()).toMatchObject({ headers: origin.headers, link: { own: [] } });
  undo();
  expect(ofCopy()).toMatchObject({ headers: [{ name: 'Riêng' }], link: { own: ['headers'] } });
  expect(docOf('ban')?.dirty).toBe(false);
});

test('bản gốc đổi trong lúc đang sửa phần khác thì đổi theo, không báo như có người sửa file', async () => {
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

test('có người sửa phần viết riêng trong file thì vẫn báo là vừa ghép', async () => {
  const told = vi.spyOn(toasts, 'toast');
  open(['address'], { url: 'https://rieng.test' });
  editDoc<'request'>('ban', { headers: [] });
  onDisk = request(copy(['address'], { url: 'https://nguoi-khac.test' }));
  joined = request(copy(['address', 'headers'], { url: 'https://nguoi-khac.test', headers: [] }));
  engine.emit({ type: 'itemsChanged', added: [], changed: ['ban'], removed: [], moved: false });
  await vi.waitFor(() => expect(ofCopy().url).toBe('https://nguoi-khac.test'));
  expect(told).toHaveBeenCalledOnce();
});

test('biết request nào theo request nào, kể cả qua bản trung gian', () => {
  open();
  useTree.setState(({ nodes }) => {
    const link = (id: string, to: string) => ({
      [id]: { ...nodes[id], link: { to, lost: false } },
    });
    return { nodes: { ...nodes, ...link('ban', 'goc'), ...link('goc', 'ban') } as never };
  });
  expect(follows('ban', 'goc')).toBe(true);
  expect(follows('bo', 'goc')).toBe(false);
  // Hai file theo nhau thành vòng thì vẫn phải dừng.
  expect(follows('ban', 'khac')).toBe(false);
});
