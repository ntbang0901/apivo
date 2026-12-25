import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { SearchResult } from '@/engine/api';
import { register } from '@/shell/registry';
import { blankRequest } from '@/state/blank';
import { docOf, editDoc } from '@/state/docs';
import { useTarget } from '@/state/reveal';
import { DialogHost } from '@/ui/dialogs';
import { type FakeEngine, fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { searchPlaces } from './places';
import { canUndo, undoReplace } from './replace';
import { SearchView } from './SearchView';
import { resetSearch } from './state';

const open = vi.hoisted(() => vi.fn());
vi.mock('@/shell/openPlace', () => ({ hasPlace: () => true, openPlace: open }));

register({ id: 'test', searchPlaces });

const doc = (url: string) => ({ kind: 'request' as const, ...blankRequest({ name: 'Sách', url }) });
const found: SearchResult = {
  items: [
    {
      id: 'books',
      kind: 'request',
      name: 'Sách',
      path: ['Cửa hàng'],
      method: 'GET',
      unsaved: true,
      total: 1,
      hits: [
        {
          place: 'address',
          pointer: '/url',
          names: [],
          line: null,
          from: 1,
          to: 3,
          before: '/',
          text: 'v1',
          after: '/books',
          next: 'v2',
          secret: false,
        },
      ],
    },
  ],
  total: 1,
  totalItems: 1,
  replaceable: 1,
  skipped: [],
  stamp: 's',
};
let engine: FakeEngine;
let warnings: { id: string; name: string; problem: 'brokenJson' }[];

beforeEach(() => {
  warnings = [];
  open.mockReset();
  engine = fakeEngine({
    'search.find': ({ scope }) => {
      if (scope.query.text === '(') throw new Error('thiếu dấu đóng ngoặc');
      return found;
    },
    'search.plan': () => ({ hits: 1, saved: 0, unsaved: 1, warnings, renamed: 0 }),
    'search.replace': () => ({
      hits: 1,
      drafts: [{ id: 'books', doc: doc('/v2/books') }],
      undo: [],
    }),
    'search.restore': () => ({ restored: 0, changed: [] }),
  });
  resetSearch();
  fillWorld([{ id: 'books', open: true, doc: doc('/') }]);
  editDoc('books', doc('/v1/books'));
  render(
    <>
      <SearchView />
      <DialogHost />
    </>,
  );
});

const box = () => screen.getByRole('textbox', { name: 'Chữ cần tìm' });

describe('khung tìm trong workspace', () => {
  it('gửi kèm bản đang sửa, và gõ có dấu thì mới phân biệt dấu', async () => {
    await userEvent.type(box(), 'sach');
    await screen.findByText('1 chỗ trong 1 phần tử');
    expect(engine.paramsOf('search.find').at(-1)?.scope).toMatchObject({
      query: { text: 'sach', marks: false },
      drafts: [{ id: 'books', doc: { url: '/v1/books' } }],
    });
    await userEvent.clear(box());
    await userEvent.type(box(), 'sách');
    await vi.waitFor(() =>
      expect(engine.paramsOf('search.find').at(-1)?.scope.query).toMatchObject({
        text: 'sách',
        marks: true,
      }),
    );
  });

  it('mũi tên xuống rồi Enter mở kết quả mà con trỏ vẫn ở ô tìm', async () => {
    await userEvent.type(box(), 'v1');
    await screen.findByText('1 chỗ trong 1 phần tử');
    await userEvent.keyboard('{ArrowDown}{Enter}');
    expect(open).toHaveBeenCalledWith('books', found.items[0]?.hits[0], false);
    expect(box()).toHaveFocus();
  });

  it('mẫu sai thì nói ngay dưới ô', async () => {
    await userEvent.type(box(), '(');
    expect(await screen.findByText('Thiếu dấu đóng ngoặc')).toBeVisible();
  });

  it('thay trong bản đang sửa, hoàn tác thì về như cũ', async () => {
    await userEvent.type(box(), 'v1');
    await userEvent.click(screen.getByRole('button', { name: 'Mở ô thay' }));
    await userEvent.type(screen.getByRole('textbox', { name: 'Thay bằng' }), 'v2');
    await userEvent.click(await screen.findByRole('button', { name: 'Thay 1 chỗ' }));
    await vi.waitFor(() => expect(docOf('books')?.doc).toMatchObject({ url: '/v2/books' }));
    expect(docOf('books')?.dirty).toBe(true);
    expect(canUndo()).toBe(true);
    await undoReplace();
    expect(docOf('books')?.doc).toMatchObject({ url: '/v1/books' });
    expect(canUndo()).toBe(false);
  });

  it('việc thay làm hỏng dữ liệu thì hỏi trước, không đồng ý thì không đổi gì', async () => {
    warnings = [{ id: 'books', name: 'Sách', problem: 'brokenJson' }];
    await userEvent.type(box(), 'v1');
    await userEvent.click(screen.getByRole('button', { name: 'Mở ô thay' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Thay 1 chỗ' }));
    expect(await screen.findByText(/JSON trong body sẽ sai cú pháp/)).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'Hủy' }));
    expect(engine.paramsOf('search.replace')).toEqual([]);
    expect(useTarget.getState().target).toBeNull();
  });
});
