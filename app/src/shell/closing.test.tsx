import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { Workspace } from 'react-resizable-panels';
import { beforeEach, describe, expect, it } from 'vitest';
import { blankRequest } from '@/state/blank';
import { editDoc, newRequest, useDocs } from '@/state/docs';
import { editExample } from '@/state/examples';
import { splitTab } from '@/state/panes';
import {
  allTabs,
  attachTabs,
  EMPTY,
  followModel,
  openTab,
  type TabData,
  tabsets,
  useTabs,
} from '@/state/tabs';
import { undoLast } from '@/state/undo';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../tests/engine';
import { exampleOf } from '../../tests/examples';
import { moveTo } from '../../tests/workspaces';
import { fillWorld } from '../../tests/world';
import { closeTabs, discardTabs } from './closing';

const show = (tabs: TabData[]) => {
  const list = tabs.map((data) => ({ id: `${data.type}:${data.id}`, data }));
  useTabs.setState({ model: { ...EMPTY, root: { type: 'tabset', id: 'main', tabs: list } } });
};

beforeEach(() => {
  fakeEngine();
  const doc = { kind: 'request' as const, ...blankRequest({ examples: [exampleOf('ok')] }) };
  const others = ['other', 'a', 'b', 'c', 'd', 'e'].map((id) => ({
    id,
    open: true,
    doc: { kind: 'request' as const, ...blankRequest() },
  }));
  fillWorld([{ id: 'saved', open: true, doc }, ...others]);
  show([]);
  render(<DialogHost />);
});

/** Khung tab thật, cho những ca cần biết tab đứng ở đâu. */
function mount() {
  render(
    <Workspace<TabData>
      defaultModel={EMPTY}
      workspaceRef={attachTabs}
      renderTab={(tab, props) => <div {...props}>{tab.data.id}</div>}
      renderTabContent={() => null}
      onModelChanged={(model) => followModel(model)}
    />,
  );
}

describe('closeTabs', () => {
  it('đóng ngay khi không có gì để mất', async () => {
    expect(await closeTabs([{ type: 'item', id: 'saved' }])).toBe(true);
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });

  it('nháp thì không hỏi gì, và vẫn còn nguyên sau khi đóng', async () => {
    const id = newRequest();
    editDoc<'request'>(id, { url: 'https://a.test/books' });
    expect(await closeTabs([{ type: 'item', id }])).toBe(true);
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(useDocs.getState().docs[id]?.doc).toMatchObject({ url: 'https://a.test/books' });
  });

  it('nháp chưa gõ gì thì đóng là hết', async () => {
    const id = newRequest();
    await closeTabs([{ type: 'item', id }]);
    expect(useDocs.getState().docs[id]).toBeUndefined();
  });

  it('nói đúng tên của request còn thay đổi chưa lưu', async () => {
    editDoc<'request'>('saved', { name: 'Danh sách sách' });
    const closed = closeTabs([{ type: 'item', id: 'saved' }]);
    expect(
      await screen.findByRole('dialog', { name: 'Save “Danh sách sách” before closing?' }),
    ).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: "Don't save" }));
    expect(await closed).toBe(true);
  });

  it('đóng tab ví dụ khi request của nó còn mở thì chữ chưa lưu vẫn nằm ở đó, không hỏi', async () => {
    const tabs = [
      { type: 'item', id: 'saved' },
      { type: 'example', id: 'ok' },
    ];
    show(tabs);
    editExample('ok', { name: 'Còn hàng' });
    expect(await closeTabs(tabs.slice(1))).toBe(true);
    expect(useDocs.getState().docs.saved?.dirty).toBe(true);
  });

  it('đóng cả tab ví dụ lẫn request thì chỉ hỏi một lần, bằng tên của request', async () => {
    const tabs = [
      { type: 'item', id: 'saved' },
      { type: 'example', id: 'ok' },
    ];
    show(tabs);
    editDoc<'request'>('saved', { name: 'Tồn kho' });
    editExample('ok', { name: 'Còn hàng' });
    const closed = closeTabs(tabs);
    expect(
      await screen.findByRole('dialog', { name: 'Save “Tồn kho” before closing?' }),
    ).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: "Don't save" }));
    expect(await closed).toBe(true);
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });

  it('giữ nguyên tab khi người dùng đổi ý', async () => {
    editDoc<'request'>('saved', { url: 'https://b.test' });
    const closed = closeTabs([{ type: 'item', id: 'saved' }]);
    await userEvent.click(await screen.findByRole('button', { name: 'Cancel' }));
    expect(await closed).toBe(false);
    expect(useDocs.getState().docs.saved?.dirty).toBe(true);
  });
});

describe('Hoàn tác khi đóng tab', () => {
  const item = (id: string): TabData => ({ type: 'item', id });
  const ids = () => allTabs().map(({ id }) => id);
  const open = (...list: string[]) =>
    act(() => {
      for (const id of list) openTab(item(id));
    });

  async function discard(tabs: TabData[]) {
    const closed = closeTabs(tabs);
    await userEvent.click(await screen.findByRole('button', { name: "Don't save" }));
    await closed;
  }

  it('trả lại đúng chữ đang gõ dở, đúng chỗ, vẫn còn dấu chưa lưu', async () => {
    mount();
    open('saved', 'other');
    act(() => editDoc<'request'>('saved', { url: 'https://a.test/dang-go' }));
    await discard([item('saved')]);
    expect(ids()).toEqual(['other']);
    await act(() => undoLast());
    expect(ids()).toEqual(['saved', 'other']);
    expect(useDocs.getState().docs.saved).toMatchObject({
      dirty: true,
      doc: { url: 'https://a.test/dang-go' },
    });
  });

  it('bỏ ba tab nằm rời nhau rồi hoàn tác thì hàng tab y như trước', async () => {
    mount();
    const all = ['a', 'b', 'c', 'd', 'e'];
    open(...all);
    act(() => {
      for (const id of ['a', 'c', 'e']) editDoc<'request'>(id, { url: `/${id}` });
    });
    act(() => discardTabs(['e', 'a', 'c'].map(item)));
    expect(ids()).toEqual(['b', 'd']);
    await act(() => undoLast());
    expect(ids()).toEqual(all);
    expect(useDocs.getState().docs.c?.doc).toMatchObject({ url: '/c' });
  });

  it('bỏ hết tab của một nửa khung rồi hoàn tác thì cách chia khung về lại', async () => {
    mount();
    open('a', 'b');
    act(() => splitTab(item('b'), 'right'));
    act(() => editDoc<'request'>('b', { url: '/b' }));
    act(() => discardTabs([item('b')]));
    expect(tabsets(useTabs.getState().model.root)).toHaveLength(1);
    await act(() => undoLast());
    const sets = tabsets(useTabs.getState().model.root);
    expect(sets.map(({ tabs }) => tabs.map((tab) => tab.data.id))).toEqual([['a'], ['b']]);
  });

  it('sang workspace khác thì không trả lại tab của workspace cũ', async () => {
    mount();
    open('a');
    act(() => editDoc<'request'>('a', { url: '/a' }));
    act(() => discardTabs([item('a')]));
    await act(() => moveTo('/kho-khac'));
    await act(() => undoLast());
    expect(ids()).toEqual([]);
  });

  it('request mới có chữ mà bị bỏ thì hoàn tác lấy lại được', async () => {
    mount();
    let id = '';
    act(() => {
      id = newRequest();
      openTab(item(id));
      editDoc<'request'>(id, { url: 'https://a.test/nhap' });
    });
    act(() => discardTabs([item(id)]));
    expect(useDocs.getState().docs[id]).toBeUndefined();
    await act(() => undoLast());
    expect(useDocs.getState().docs[id]?.doc).toMatchObject({ url: 'https://a.test/nhap' });
    expect(ids()).toContain(id);
  });
});
