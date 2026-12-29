import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { ReplaceUndo, SearchResult, WorkspaceInfo } from '@/engine/api';
import { register } from '@/shell/registry';
import { blankRequest } from '@/state/blank';
import { docOf, editDoc } from '@/state/docs';
import { useTarget } from '@/state/reveal';
import { useSession } from '@/state/session';
import { GLOBALS } from '@/state/tree';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { type FakeEngine, fakeEngine } from '../../../tests/engine';
import { moveTo } from '../../../tests/workspaces';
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
  unread: [],
  presets: [],
  stamp: 's',
};
let engine: FakeEngine;
/** Each test is spaced far enough from the previous one not to count as a double click. */
let time = 0;
let warnings: { id: string; name: string; problem: 'brokenJson' }[];
/** Items written to file by the coming replace. */
let written: ReplaceUndo[];
/** What the user does while the engine is replacing, or undoing. */
let meanwhile: () => void;

beforeEach(() => {
  time += 10_000;
  vi.spyOn(performance, 'now').mockReturnValue(time);
  warnings = [];
  written = [];
  meanwhile = () => {};
  open.mockReset();
  engine = fakeEngine({
    'search.find': ({ scope }) => {
      if (scope.query.text === '(') throw new Error('thiếu dấu đóng ngoặc');
      if (scope.query.text === 'hỏng') return { ...found, unread: ['books', GLOBALS] };
      return found;
    },
    'search.plan': () => ({ hits: 1, saved: 0, unsaved: 1, warnings, renamed: [] }),
    'search.replace': () => {
      meanwhile();
      return { hits: 1, drafts: [{ id: 'books', doc: doc('/v2/books') }], undo: written };
    },
    'search.restore': () => {
      meanwhile();
      return { restored: 0, changed: [] };
    },
  });
  resetSearch();
  fillWorld([
    { id: 'books', open: true, doc: doc('/') },
    { id: 'authors', open: true, doc: { ...doc('/v2/authors'), name: 'Tác giả' } },
  ]);
  editDoc('books', doc('/v1/books'));
  render(
    <>
      <SearchView />
      <DialogHost />
      <ToastHost />
    </>,
  );
});

const box = () => screen.getByRole('textbox', { name: 'Text to find' });

describe('the workspace search pane', () => {
  it('sends along unsaved edits, and only typed accents distinguish accents', async () => {
    await userEvent.type(box(), 'sach');
    // The fake engine answers every text alike, so seeing results does not mean it searched the latest text.
    await vi.waitFor(() =>
      expect(engine.paramsOf('search.find').at(-1)?.scope).toMatchObject({
        query: { text: 'sach', marks: false },
        drafts: [{ id: 'books', doc: { url: '/v1/books' } }],
      }),
    );
    await userEvent.clear(box());
    await userEvent.type(box(), 'sách');
    await vi.waitFor(() =>
      expect(engine.paramsOf('search.find').at(-1)?.scope.query).toMatchObject({
        text: 'sách',
        marks: true,
      }),
    );
  });

  it('arrow down then Enter opens a result while focus stays in the search box', async () => {
    await userEvent.type(box(), 'v1');
    await screen.findByText('1 match in 1 item');
    await userEvent.keyboard('{ArrowDown}{Enter}');
    expect(open).toHaveBeenCalledWith('books', found.items[0]?.hits[0], false);
    expect(box()).toHaveFocus();
  });

  it('typing then Enter at once opens the first match of what was just typed', async () => {
    await userEvent.type(box(), 'v1{Enter}');
    await vi.waitFor(() =>
      expect(open).toHaveBeenCalledWith('books', found.items[0]?.hits[0], false),
    );
    expect(engine.paramsOf('search.find').at(-1)?.scope.query.text).toBe('v1');
  });

  it('pressing buttons around the search box keeps focus where typing continues', async () => {
    await userEvent.type(box(), 'v1');
    await userEvent.click(screen.getByRole('button', { name: 'Whole word' }));
    expect(box()).toHaveFocus();
    await userEvent.click(screen.getByRole('button', { name: 'Show the replace field' }));
    expect(screen.getByRole('textbox', { name: 'Replace with' })).toHaveFocus();
    await userEvent.click(screen.getByRole('button', { name: 'Hide the replace field' }));
    expect(box()).toHaveFocus();
    await userEvent.click(screen.getByRole('button', { name: 'Search again' }));
    expect(box()).toHaveFocus();
    expect(box()).toHaveValue('');
  });

  it('a broken file is named, since the text searched for may be in it', async () => {
    await userEvent.type(box(), 'hỏng');
    expect(await screen.findByText(/^The files of Sách, Globals are broken/)).toBeVisible();
  });

  it('a bad pattern is said right under the box', async () => {
    await userEvent.type(box(), '(');
    expect(await screen.findByText('Thiếu dấu đóng ngoặc')).toBeVisible();
  });

  it('replacing in unsaved edits, undo restores them', async () => {
    await userEvent.type(box(), 'v1');
    await userEvent.click(screen.getByRole('button', { name: 'Show the replace field' }));
    await userEvent.type(screen.getByRole('textbox', { name: 'Replace with' }), 'v2');
    await userEvent.click(await screen.findByRole('button', { name: 'Replace 1 match' }));
    await vi.waitFor(() => expect(docOf('books')?.doc).toMatchObject({ url: '/v2/books' }));
    expect(docOf('books')?.dirty).toBe(true);
    expect(canUndo()).toBe(true);
    await undoReplace();
    expect(docOf('books')?.doc).toMatchObject({ url: '/v1/books' });
    expect(canUndo()).toBe(false);
  });

  it('a replace that would corrupt data asks first, and declining changes nothing', async () => {
    warnings = [{ id: 'books', name: 'Sách', problem: 'brokenJson' }];
    await userEvent.type(box(), 'v1');
    await userEvent.click(screen.getByRole('button', { name: 'Show the replace field' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Replace 1 match' }));
    expect(await screen.findByText(/the JSON body will no longer be valid/)).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(engine.paramsOf('search.replace')).toEqual([]);
    expect(useTarget.getState().target).toBeNull();
  });

  /** Searches `v1`, opens the replace box and returns the replace button. */
  async function readyToReplace() {
    await userEvent.type(box(), 'v1');
    await userEvent.click(screen.getByRole('button', { name: 'Show the replace field' }));
    return screen.findByRole('button', { name: 'Replace 1 match' });
  }

  it('double clicking replace replaces once', async () => {
    await userEvent.dblClick(await readyToReplace());
    await vi.waitFor(() => expect(canUndo()).toBe(true));
    expect(engine.paramsOf('search.replace')).toHaveLength(1);
  });

  it('text typed while replacing is not overwritten', async () => {
    meanwhile = () => editDoc('books', { url: '/v1/books?gõ-thêm' });
    await userEvent.click(await readyToReplace());
    await screen.findByText(/1 item was edited meanwhile/);
    expect(docOf('books')?.doc).toMatchObject({ url: '/v1/books?gõ-thêm' });
  });

  it('an item half edited after replacing is left alone by undo', async () => {
    const before = { ...doc('/v1/authors'), name: 'Tác giả' };
    written = [{ id: 'authors', revision: '1', doc: before }];
    await userEvent.click(await readyToReplace());
    await vi.waitFor(() => expect(canUndo()).toBe(true));
    editDoc('authors', { method: 'POST' });
    void undoReplace();
    expect(await screen.findByText(/^Tác giả will stay as they are now/)).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'Undo the rest' }));
    await vi.waitFor(() => expect(docOf('books')?.doc).toMatchObject({ url: '/v1/books' }));
    expect(engine.paramsOf('search.restore')).toEqual([{ items: [], skipChanged: true }]);
  });

  it('switching workspaces during a replace, undo does not write into that one', async () => {
    written = [{ id: 'books', revision: '1', doc: doc('/v1/books') }];
    // A workspace created from the same template also has an item with this ID.
    const twin = { id: 'ban-sao', name: 'Bản sao', path: '/ban-sao' } as WorkspaceInfo;
    meanwhile = () => useSession.setState({ workspace: twin });
    await userEvent.click(await readyToReplace());
    await userEvent.click(await screen.findByRole('button', { name: 'Undo' }));
    expect(await screen.findByText('It was made in another workspace.')).toBeVisible();
    expect(engine.paramsOf('search.restore')).toEqual([]);
    useSession.setState({ workspace: null });
  });

  it('switching workspaces during undo leaves the same-ID item there alone', async () => {
    await userEvent.click(await readyToReplace());
    await vi.waitFor(() => expect(canUndo()).toBe(true));
    const twin = { id: 'books', open: true, doc: doc('/cua-ban-sao') };
    meanwhile = () => moveTo('ban-sao', [twin]);
    await undoReplace();
    expect(docOf('books')?.doc).toMatchObject({ url: '/cua-ban-sao' });
    useSession.setState({ workspace: null });
  });

  it('a notice left from another workspace says why it cannot undo', async () => {
    await userEvent.click(await readyToReplace());
    const undo = await screen.findByRole('button', { name: 'Undo' });
    const workspace = { id: 'khac', name: 'Khác', path: '/khac' } as WorkspaceInfo;
    useSession.setState({ workspace });
    await userEvent.click(undo);
    expect(await screen.findByText('It was made in another workspace.')).toBeVisible();
    expect(engine.paramsOf('search.restore')).toEqual([]);
    useSession.setState({ workspace: null });
  });
});
