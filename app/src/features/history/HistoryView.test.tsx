import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { HistoryEntry } from '@/engine/api';
import { useSettings } from '@/state/settings';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../tests/engine';
import { entryOf, sentOf } from '../../../tests/history';
import { fillWorld } from '../../../tests/world';
import { useFeeds } from './feeds';
import { HistoryView } from './HistoryView';
import { askForFocus, NO_FILTER, select, useHistoryView } from './view';

let entries: HistoryEntry[];

function open(settings?: Parameters<typeof fillWorld>[1]) {
  const engine = fakeEngine({
    'history.list': ({ text }) => (text ? [] : entries),
    'history.remove': ({ ids }) => {
      entries = entries.filter(({ id }) => !ids.includes(id));
      return null;
    },
    'history.request': ({ id }) => sentOf(entryOf(id)),
    'history.usage': () => ({ count: 3, kept: 1, bytes: 10 }),
  });
  fillWorld([], settings);
  render(
    <>
      <HistoryView />
      <DialogHost />
      <ToastHost />
    </>,
  );
  return engine;
}

beforeEach(() => {
  // jsdom lays nothing out, so the list is 0 pixels high and draws no rows.
  vi.spyOn(Element.prototype, 'clientHeight', 'get').mockReturnValue(600);
  useFeeds.setState({}, true);
  useHistoryView.setState({ filter: NO_FILTER, selected: new Set(), cursor: null, anchor: null });
  entries = [
    entryOf(3, { name: 'Đơn hàng', method: 'POST', status: 503 }),
    entryOf(2, { kept: true }),
    entryOf(1, { status: null, error: 'không kết nối được tới a.test' }),
  ];
});

const row = (name: RegExp) => screen.findByRole('option', { name });

describe('the History section', () => {
  it('reads the whole result to screen readers, not by color alone', async () => {
    open();
    expect(await row(/POST a\.test\/3, 503, Đơn hàng/)).toBeVisible();
    expect(await row(/a\.test\/2, 200, .*Pinned/)).toBeVisible();
    expect(await row(/a\.test\/1, không kết nối được/)).toHaveTextContent('Error');
  });

  it('select a range with Shift and arrows, delete and undo', async () => {
    const engine = open();
    await row(/a\.test\/3/);
    select([3]);
    screen.getByRole('listbox').focus();
    await userEvent.keyboard('{Shift>}{ArrowDown}{/Shift}');
    expect(screen.getByRole('toolbar')).toHaveTextContent('2 rows');
    await userEvent.keyboard('{Delete}');
    expect(engine.paramsOf('history.remove')).toEqual([{ ids: [3, 2] }]);
    await waitFor(() => expect(screen.getAllByRole('option')).toHaveLength(1));
    expect(await row(/a\.test\/1/)).toHaveAttribute('aria-selected', 'true');
    await userEvent.click(await screen.findByRole('button', { name: 'Undo' }));
    expect(engine.paramsOf('history.restore')).toEqual([{ ids: [3, 2] }]);
  });

  it('opened by shortcut you can search at once, arrow down enters the list', async () => {
    askForFocus();
    open();
    await row(/a\.test\/3/);
    expect(screen.getByRole('searchbox')).toHaveFocus();
    await userEvent.keyboard('{ArrowDown}');
    expect(screen.getByRole('listbox')).toHaveFocus();
    expect(await row(/a\.test\/3/)).toHaveAttribute('aria-selected', 'true');
  });

  it('finding nothing offers to clear the filters', async () => {
    open();
    await row(/a\.test\/3/);
    await userEvent.type(screen.getByRole('searchbox'), 'khong co');
    expect(await screen.findByText('No sends match')).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'Clear filter' }));
    expect(await row(/a\.test\/3/)).toBeVisible();
    expect(screen.getByRole('searchbox')).toHaveValue('');
  });

  it('turned off with nothing yet, it can be turned on right there', async () => {
    entries = [];
    const off = { enabled: false, saveResponses: true, maxResponseMb: 5, keep: 1000 };
    open({ history: off });
    await userEvent.click(await screen.findByRole('button', { name: 'Turn on history' }));
    expect(useSettings.getState().history.enabled).toBe(true);
    expect(await screen.findByText('Nothing sent yet')).toBeVisible();
  });

  it('clearing all asks, and says pinned sends are kept', async () => {
    const engine = open();
    await userEvent.click(screen.getByRole('button', { name: 'More actions for history' }));
    await userEvent.click(await screen.findByRole('menuitem', { name: 'Clear all…' }));
    const dialog = await screen.findByRole('dialog');
    expect(dialog).toHaveTextContent(
      '2 sends are deleted from this machine permanently. 1 pinned one is kept.',
    );
    await userEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }));
    expect(engine.paramsOf('history.clear')).toEqual([]);
  });
});
