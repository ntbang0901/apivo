import { act, render, screen, waitFor } from '@testing-library/react';
import { createElement } from 'react';
import { beforeEach, describe, expect, it } from 'vitest';
import type { HistoryEntry } from '@/engine/api';
import { blankCollection, blankRequest } from '@/state/blank';
import { useDocs } from '@/state/docs';
import { useSends } from '@/state/send';
import { useSession } from '@/state/session';
import { useTree } from '@/state/tree';
import { ToastHost } from '@/ui/toast';
import { type FakeEngine, fakeEngine } from '../../../tests/engine';
import { entryOf, reportOf, sentOf } from '../../../tests/history';
import { moveTo } from '../../../tests/workspaces';
import { fillWorld, type Item } from '../../../tests/world';
import { ownerOf } from './owners';
import { resend, stopResending, useResending } from './resend';
import { useViewings } from './viewing';

const SAVED = 'da-luu';
const history: HistoryEntry[] = [3, 2, 1].map((id) => entryOf(id, { item: SAVED }));
const find = (id: number) => history.find((one) => one.id === id) ?? entryOf(id, { item: 'nhap' });
const world: Item[] = [
  { id: 'c', doc: { kind: 'collection', ...blankCollection('API') } },
  { id: SAVED, parent: 'c', doc: { kind: 'request', ...blankRequest() } },
];
let engine: FakeEngine;
let whileSending: () => void;

beforeEach(() => {
  whileSending = () => {};
  useViewings.setState({}, true);
  useSends.setState({ sending: {}, reports: {} });
  engine = fakeEngine({
    'history.request': ({ id }) => sentOf(find(id)),
    'request.send': () => {
      whileSending();
      return reportOf('gui-lai', 9);
    },
  });
  fillWorld(world);
});

const sent = () => engine.paramsOf('request.send').map(({ request }) => request);

describe('resending', () => {
  it('one by one in the order sent, with the exact old content', async () => {
    await resend([3, 1, 2]);
    expect(sent().map(({ doc }) => doc.url)).toEqual([
      'https://a.test/1',
      'https://a.test/2',
      'https://a.test/3',
    ]);
    expect(sent()[0]?.item).toBe(SAVED);
  });

  it('a request removed from the tree can still be resent', async () => {
    useTree.setState({ nodes: {} });
    await resend([1, 2]);
    expect(sent()[0]?.item).toBeUndefined();
  });

  it("a draft's resend stays among that draft's sends", async () => {
    await resend([8]);
    expect(sent()[0]?.draft).toBe('nhap');
    const [tab = ''] = Object.keys(useDocs.getState().docs);
    expect(tab).not.toBe('nhap');
    expect(ownerOf(tab)).toBe('nhap');
  });

  it('switching workspaces midway stops sending the rest', async () => {
    whileSending = () => useSession.setState({ workspace: { id: 'khac' } as never });
    await resend([1, 2, 3]);
    expect(sent()).toHaveLength(1);
    expect(useResending.getState().now).toBeNull();
  });

  it('pressing stop without reaching the engine says so', async () => {
    render(createElement(ToastHost));
    engine = fakeEngine({
      'history.request': ({ id }) => sentOf(find(id)),
      'request.send': () => new Promise<never>(() => {}),
      'request.cancel': () => {
        throw new Error('không liên lạc được với phần ruột của app');
      },
    });
    void resend([1]);
    await waitFor(() => expect(useResending.getState().now?.send).toBeTruthy());
    await act(stopResending);
    expect((await screen.findAllByText("Couldn't stop the run"))[0]).toBeVisible();
    useResending.setState({ now: null });
  });

  it('answers arriving after switching workspaces do not open there', async () => {
    whileSending = () => moveTo('khac', world);
    await resend([8]);
    expect(useDocs.getState().docs).toEqual({});
    whileSending = () => moveTo('khac nua', world);
    await resend([1]);
    expect(useSends.getState().reports).toEqual({});
  });
});
