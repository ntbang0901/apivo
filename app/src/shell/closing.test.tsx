import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import { blankRequest } from '@/state/blank';
import { editDoc, newRequest, useDocs } from '@/state/docs';
import { editExample } from '@/state/examples';
import { EMPTY, type TabData, useTabs } from '@/state/tabs';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../tests/engine';
import { exampleOf } from '../../tests/examples';
import { fillWorld } from '../../tests/world';
import { closeTabs } from './closing';

const show = (tabs: TabData[]) => {
  const list = tabs.map((data) => ({ id: `${data.type}:${data.id}`, data }));
  useTabs.setState({ model: { ...EMPTY, root: { type: 'tabset', id: 'main', tabs: list } } });
};

beforeEach(() => {
  fakeEngine();
  const doc = { kind: 'request' as const, ...blankRequest({ examples: [exampleOf('ok')] }) };
  fillWorld([{ id: 'saved', open: true, doc }]);
  show([]);
  render(<DialogHost />);
});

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
      await screen.findByRole('dialog', { name: 'Lưu “Danh sách sách” trước khi đóng?' }),
    ).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'Không lưu' }));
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
      await screen.findByRole('dialog', { name: 'Lưu “Tồn kho” trước khi đóng?' }),
    ).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'Không lưu' }));
    expect(await closed).toBe(true);
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });

  it('giữ nguyên tab khi người dùng đổi ý', async () => {
    editDoc<'request'>('saved', { url: 'https://b.test' });
    const closed = closeTabs([{ type: 'item', id: 'saved' }]);
    await userEvent.click(await screen.findByRole('button', { name: 'Hủy' }));
    expect(await closed).toBe(false);
    expect(useDocs.getState().docs.saved?.dirty).toBe(true);
  });
});
