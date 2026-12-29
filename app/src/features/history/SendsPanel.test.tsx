import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { HistoryEntry } from '@/engine/api';
import { blankCollection, blankRequest } from '@/state/blank';
import { showReport, useSends } from '@/state/send';
import { type FakeEngine, fakeEngine } from '../../../tests/engine';
import { entryOf, reportOf, sentOf } from '../../../tests/history';
import { fillWorld } from '../../../tests/world';
import { refreshFeed, useFeeds } from './feeds';
import { useResending } from './resend';
import { SendsPanel } from './SendsPanel';
import { useViewings } from './viewing';

const ID = 'da-luu';
let entries: HistoryEntry[];
let isDown: boolean;
let engine: FakeEngine;

beforeEach(() => {
  Element.prototype.scrollIntoView = () => {};
  isDown = false;
  entries = [4, 3, 2, 1].map((id) => entryOf(id, { item: ID, status: 200 + id }));
  useFeeds.setState({}, true);
  useViewings.setState({}, true);
  useSends.setState({ sending: {}, reports: {} });
  useResending.setState({ now: null });
  engine = fakeEngine({
    'history.list': () => {
      if (isDown) throw new Error('mất liên lạc');
      return entries;
    },
    'history.remove': ({ ids }) => {
      entries = entries.filter(({ id }) => !ids.includes(id));
      return null;
    },
    'history.open': ({ id }) => ({
      request: sentOf(entryOf(id, { item: ID })),
      bodySaved: true,
      report: reportOf(`mo-${id}`, id),
    }),
  });
  fillWorld([
    { id: 'c', doc: { kind: 'collection', ...blankCollection('API') } },
    { id: ID, parent: 'c', open: true, doc: { kind: 'request', ...blankRequest() } },
  ]);
  showReport(ID, reportOf('vua-gui', 4));
  render(<SendsPanel tab={{ key: ID, type: 'item', id: ID } as never} />);
});

const options = () => screen.getAllByRole('option');

describe('the sends of the open request', () => {
  it('pressing Delete repeatedly removes sends one by one, from the viewed one downward', async () => {
    await waitFor(() => expect(options()).toHaveLength(4));
    screen.getByRole('listbox').focus();
    await userEvent.keyboard('{Delete}');
    await waitFor(() => expect(options()[0]).toHaveAttribute('aria-selected', 'true'));
    expect(options()).toHaveLength(3);
    await userEvent.keyboard('{Delete}');
    await waitFor(() => expect(options()).toHaveLength(2));
    expect(engine.paramsOf('history.remove')).toEqual([{ ids: [4] }, { ids: [3] }]);
  });

  it('a failed reread reports the error while keeping the current list', async () => {
    await waitFor(() => expect(options()).toHaveLength(4));
    isDown = true;
    await act(() => refreshFeed(ID));
    expect(screen.getByRole('alert')).toHaveTextContent('Mất liên lạc');
    expect(options()).toHaveLength(4);
    isDown = false;
    await userEvent.click(screen.getByRole('button', { name: 'Try again' }));
    await waitFor(() => expect(screen.queryByRole('alert')).toBeNull());
  });

  it('while resending, Send again cannot be pressed again, and there is a stop button', async () => {
    await waitFor(() => expect(options()).toHaveLength(4));
    act(() => useResending.setState({ now: { done: 0, total: 3, send: 'x' } }));
    expect(screen.getByRole('button', { name: 'Stop' })).toBeVisible();
    const [more] = screen.getAllByRole('button', { name: /More actions for the send/ });
    await userEvent.click(more as HTMLElement);
    const again = await screen.findByRole('menuitem', { name: 'Send again' });
    expect(again).toHaveAttribute('aria-disabled', 'true');
  });
});
