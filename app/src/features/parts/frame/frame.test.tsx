import { act, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { WebSocketDoc } from '@/engine/api';
import { ItemTab } from '@/shell/ItemTab';
import { showPane } from '@/shell/layout';
import { register } from '@/shell/registry';
import { blankRequest } from '@/state/blank';
import { docOf, newRequest, useDocs } from '@/state/docs';
import { useDrafts } from '@/state/drafts';
import { newDraft, useTabs } from '@/state/tabs';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../../tests/engine';
import { fakeSocketKind, socket } from '../../../../tests/kinds';
import { fillWorld } from '../../../../tests/world';
import { FEATURES } from '../..';
import { ItemFrame } from './ItemFrame';

const calls: string[] = [];
// Thử việc chung của một loại mục bằng loại giả, nên để tính năng WebSocket thật ra ngoài.
register(...FEATURES.filter(({ id }) => id !== 'sockets'), {
  id: 'fakeSocket',
  itemKinds: [fakeSocketKind(calls)],
});

const current = (id: string) => docOf(id)?.doc as unknown as WebSocketDoc & { kind: string };

beforeEach(() => {
  document.documentElement.lang = 'vi';
  // Trong jsdom mọi thứ nằm ở góc (0, 0) nên thanh chia nuốt mất cú bấm chuột.
  showPane('request');
  calls.length = 0;
  fakeEngine({
    'variables.visible': () => [],
    'variables.dynamic': () => [],
    'item.lineage': () => [],
  });
  fillWorld([
    {
      id: 'saved',
      doc: { kind: 'request', ...blankRequest({ url: 'https://a.test' }) },
      open: true,
    },
  ]);
});

const show = (id: string) =>
  render(
    <ItemFrame
      id={id}
      address={<input aria-label="Địa chỉ" />}
      answer={<p>Tin nhắn</p>}
      busy={false}
    />,
  );

describe('khung chung của một mục', () => {
  it('chỉ hiện những mục mà loại này dùng được và sửa đúng phần chung', async () => {
    const id = newDraft(socket({ url: 'wss://a.test/phòng' }));
    show(id);
    const bar = screen.getByRole('tablist', { name: 'Các mục của WebSocket' });
    expect(
      within(bar)
        .getAllByRole('tab')
        .map((tab) => tab.textContent),
    ).toEqual(['Tài liệu', 'Params', 'Xác thực', 'Headers']);
    await userEvent.click(within(bar).getByRole('tab', { name: 'Headers' }));
    await userEvent.type(screen.getByRole('combobox', { name: 'Tên, dòng 1' }), 'X-Phòng');
    expect(current(id).headers.map(({ name }) => name)).toEqual(['X-Phòng']);
    expect(current(id).kind).toBe('websocket');
    expect(screen.getByRole('textbox', { name: 'Tên mục' })).toHaveValue('/phòng');
  });

  it('nháp trống thì không kể, gõ địa chỉ rồi thì thành một nháp mang tên theo địa chỉ', () => {
    const id = newDraft(socket(), null, { blank: true });
    let drafts: { name: string; kind: string; method: string | null }[] = [];
    function Drafts() {
      drafts = useDrafts();
      return null;
    }
    const view = render(<Drafts />);
    expect(drafts).toEqual([]);
    act(() => {
      useTabs.setState({ active: { type: 'item', id } });
    });
    view.unmount();
    const typed = newDraft(socket({ url: 'wss://a.test/chat' }));
    render(<Drafts />);
    expect(drafts).toMatchObject([{ id: typed, name: '/chat', kind: 'websocket', method: null }]);
  });
});

describe('đổi loại', () => {
  const open = async () => {
    await userEvent.click(screen.getByRole('button', { name: 'Method: GET' }));
  };

  it('đổi một request chưa lưu, giữ địa chỉ và header, hoàn tác được', async () => {
    const id = newRequest({
      url: 'https://a.test/phòng',
      headers: [{ name: 'X-A', value: '1', description: '', enabled: true }],
    });
    render(
      <>
        <ItemTab tab={{ type: 'item', id }} />
        <ToastHost />
      </>,
    );
    await open();
    await userEvent.click(await screen.findByRole('menuitem', { name: 'WebSocket' }));
    expect(current(id)).toMatchObject({
      kind: 'websocket',
      url: 'https://a.test/phòng',
      headers: [{ name: 'X-A', value: '1' }],
    });
    await userEvent.click(await screen.findByRole('button', { name: 'Hoàn tác' }));
    expect(current(id).kind).toBe('request');
  });

  it('request đã lưu thì tạo một bản mới bên cạnh, bản cũ giữ nguyên', async () => {
    render(<ItemTab tab={{ type: 'item', id: 'saved' }} />);
    await open();
    await userEvent.click(
      await screen.findByRole('menuitem', { name: 'Tạo WebSocket từ request này' }),
    );
    expect(docOf('saved')?.doc.kind).toBe('request');
    const made = Object.values(useDocs.getState().docs);
    expect(made.map(({ doc }) => doc.kind)).toContain('websocket');
  });
});
