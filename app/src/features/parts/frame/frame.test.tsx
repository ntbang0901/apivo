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
// Tests what an item kind shares with a fake kind, so the real WebSocket feature stays out.
register(...FEATURES.filter(({ id }) => id !== 'sockets'), {
  id: 'fakeSocket',
  itemKinds: [fakeSocketKind(calls)],
});

const current = (id: string) => docOf(id)?.doc as unknown as WebSocketDoc & { kind: string };

beforeEach(() => {
  document.documentElement.lang = 'en';
  // In jsdom everything sits at corner (0, 0), so the divider swallows the click.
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

describe('the shared frame of an item', () => {
  it('shows only the sections this kind can use and edits the right shared part', async () => {
    const id = newDraft(socket({ url: 'wss://a.test/phòng' }));
    show(id);
    const bar = screen.getByRole('tablist', { name: 'WebSocket sections' });
    expect(
      within(bar)
        .getAllByRole('tab')
        .map((tab) => tab.textContent),
    ).toEqual(['Docs', 'Params', 'Authorization', 'Headers']);
    await userEvent.click(within(bar).getByRole('tab', { name: 'Headers' }));
    await userEvent.type(screen.getByRole('combobox', { name: 'Name, row 1' }), 'X-Phòng');
    expect(current(id).headers.map(({ name }) => name)).toEqual(['X-Phòng']);
    expect(current(id).kind).toBe('websocket');
    expect(screen.getByRole('textbox', { name: 'Item name' })).toHaveValue('/phòng');
  });

  it('an empty draft is not counted; typing an address makes it a draft named after the address', () => {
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

describe('switching kind', () => {
  const open = async () => {
    await userEvent.click(screen.getByRole('button', { name: 'Method: GET' }));
  };

  it('switching an unsaved request keeps address and headers and can be undone', async () => {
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
    await userEvent.click(await screen.findByRole('button', { name: 'Undo' }));
    expect(current(id).kind).toBe('request');
  });

  it('a saved request gets a new copy beside it and the old one stays', async () => {
    render(<ItemTab tab={{ type: 'item', id: 'saved' }} />);
    await open();
    await userEvent.click(
      await screen.findByRole('menuitem', { name: 'New WebSocket from this request' }),
    );
    expect(docOf('saved')?.doc.kind).toBe('request');
    const made = Object.values(useDocs.getState().docs);
    expect(made.map(({ doc }) => doc.kind)).toContain('websocket');
  });
});
