import { act, render, screen, waitFor, within } from '@testing-library/react';
import { userEvent } from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { BodyDifference, ComparedAnswers, HeaderDifference, TreeNode } from '@/engine/api';
import { blankRequest } from '@/state/blank';
import { editDoc } from '@/state/docs';
import { editExample } from '@/state/examples';
import { recall, remember } from '@/state/memory';
import { useSends } from '@/state/send';
import { openTab } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { fakeEngine } from '../../../../tests/engine';
import { exampleOf } from '../../../../tests/examples';
import { entryOf, reportOf } from '../../../../tests/history';
import { fillWorld } from '../../../../tests/world';
import { BaselineTool } from './BaselineTool';
import { CompareTab } from './CompareTab';
import { differencesOf } from './differences';
import { sendsCompare } from './menus';
import { sentOf, sentTitle, suggestChoices } from './sides';

vi.mock('@/state/tabs', async (original) => ({ ...(await original<object>()), openTab: vi.fn() }));

const answers = (some: Partial<ComparedAnswers> = {}): ComparedAnswers => ({
  count: 0,
  status: null,
  headers: [],
  form: 'json',
  bodyCount: 0,
  changes: [],
  texts: null,
  sizes: [7, 7],
  masked: false,
  unread: [],
  problem: null,
  ...some,
});
const change = (some: Partial<BodyDifference>): BodyDifference => ({
  kind: 'changed',
  path: '',
  pattern: '',
  left: '1',
  right: '2',
  leftLine: 2,
  rightLine: 2,
  ...some,
});
const header = (some: Partial<HeaderDifference>): HeaderDifference => ({
  name: 'X-Kho',
  kind: 'changed',
  left: 'a',
  right: 'b',
  ignored: false,
  secret: false,
  ...some,
});
const answered = (id: string, history: number | null) => ({
  ...reportOf(id, history),
  response: { status: 200 } as never,
});

const fill = (examples = [exampleOf('ok'), exampleOf('mốc', { baseline: true })]) => {
  useSends.setState({ reports: {} });
  fillWorld([
    { id: 'kho', open: true, doc: { kind: 'request', ...blankRequest({ examples }) } },
    { id: 'khác', doc: { kind: 'request', ...blankRequest() } },
  ]);
};

beforeEach(() => {
  fakeEngine();
  fill();
});

describe('the difference list', () => {
  it('each difference is one sentence, and one inside an array can be ignored in every element', () => {
    const list = differencesOf(
      answers({
        status: [200, 500],
        changes: [
          change({ path: '$.items[0].left', pattern: '$.items[*].left', left: '5', right: '4' }),
          change({ kind: 'added', path: '$.ghi chú', pattern: '$.ghi chú', right: '"🐸"' }),
          change({
            kind: 'removed',
            left: 'dòng cũ',
            right: null,
            leftLine: 1200,
            rightLine: null,
          }),
        ],
      }),
    );
    expect(list.map(({ place, words }) => `${place}: ${words}`)).toEqual([
      'Status code: 200 became 500',
      '$.items[0].left: 5 became 4',
      '$.ghi chú: Added "🐸"',
      'Line 1,200: Removed dòng cũ',
    ]);
    expect(list.map(({ ignores }) => ignores)).toEqual([
      ['status'],
      ['$.items[0].left', '$.items[*].left'],
      ['$.ghi chú'],
      [],
    ]);
  });

  it('a secret header only reports that it changed, an ignored header is not listed', () => {
    const list = differencesOf(
      answers({
        headers: [
          header({ name: 'Set-Cookie', left: 'sid=mot', right: 'sid=hai', secret: true }),
          header({ name: 'Date', ignored: true }),
        ],
      }),
    );
    expect(list).toHaveLength(1);
    expect(list[0]).toMatchObject({
      place: 'Header Set-Cookie',
      words: 'The value changed',
      ignores: ['header:Set-Cookie'],
    });
  });
});

describe('preselecting the two sides', () => {
  const sends = [entryOf(9), entryOf(8, { status: null }), entryOf(7)];

  it('the baseline on the left, the response shown on the right', () => {
    useSends.setState({ reports: { kho: answered('kho', 9) } });
    expect(suggestChoices('kho', sends)).toEqual({
      left: { type: 'example', id: 'mốc' },
      right: { type: 'shown' },
    });
  });

  it('without a baseline it compares with the previous send that had a response', () => {
    fill([exampleOf('ok')]);
    useSends.setState({ reports: { kho: answered('kho', 9) } });
    expect(suggestChoices('kho', sends).left).toMatchObject({ type: 'sent', sent: { id: 7 } });
  });

  it('with nothing else to compare it stays empty rather than comparing a thing with itself', () => {
    fill([exampleOf('ok')]);
    const left = { type: 'example', id: 'ok' } as const;
    expect(suggestChoices('kho', [], { left, right: null })).toEqual({ left, right: null });
  });
});

describe('comparing from history', () => {
  const labels = (...sends: Parameters<typeof sendsCompare>[0]) =>
    sendsCompare(sends).map(({ label }) => label);

  it("two sends of one request open that request's pane, older on the left", () => {
    const sends = [entryOf(9, { item: 'kho' }), entryOf(7, { item: 'kho' })];
    sendsCompare(sends)[0]?.onSelect?.();
    expect(openTab).toHaveBeenLastCalledWith({ type: 'compare', id: 'kho' });
    expect(recall('compare kho', null)).toMatchObject({
      left: { sent: { id: 7 } },
      right: { sent: { id: 9 } },
    });
  });

  it('two different requests, or a deleted one, can still be compared', () => {
    sendsCompare([entryOf(9, { item: 'kho' }), entryOf(7, { item: 'đã xóa' })])[0]?.onSelect?.();
    expect(openTab).toHaveBeenLastCalledWith({ type: 'compare', id: 'history' });
  });

  it('a send without a response, or more than two selected, offers no compare', () => {
    expect(labels(entryOf(9), entryOf(8, { status: null }))).toEqual([]);
    expect(labels(entryOf(9), entryOf(8), entryOf(7))).toEqual([]);
  });
});

describe('khung so', () => {
  const list = () => screen.getByRole('list', { name: 'Differences' });

  it('while comparing again the old result, section and cursor stay', async () => {
    const changes = [
      header({ name: 'X-Mot' }),
      header({ name: 'X-Hai' }),
      header({ name: 'X-Ba' }),
    ];
    let finish: (() => void) | undefined;
    let calls = 0;
    fakeEngine({
      'history.list': () => [],
      'example.compare': async ({ rules }) => {
        calls += 1;
        if (calls > 1) await new Promise<void>((done) => (finish = done));
        const left = changes.filter(({ name }) => !rules?.ignored.includes(`header:${name}`));
        return answers({ count: left.length, headers: left, form: 'json' });
      },
    });
    const sent = (id: number) => ({ type: 'sent', sent: sentOf(entryOf(id)) });
    remember('compare kho', { left: sent(7), right: sent(9) });
    render(<CompareTab tab={{ type: 'compare', id: 'kho' }} />);
    await userEvent.click(await screen.findByRole('tab', { name: /Headers/ }));
    const first = () => within(list()).getAllByRole('button', { name: 'Ignore this' })[0];
    const button = first();
    button?.focus();
    await userEvent.keyboard('{Enter}');
    await waitFor(() => expect(finish).toBeDefined());
    expect(within(list()).getAllByRole('listitem')).toHaveLength(3);
    finish?.();
    await waitFor(() => expect(within(list()).getAllByRole('listitem')).toHaveLength(2));
    expect(first()).toHaveFocus();
    expect(screen.getByRole('tab', { name: /Headers/ })).toHaveAttribute('aria-selected', 'true');
  });
});

describe('names of the sends', () => {
  const now = Date.UTC(2026, 0, 5, 5);
  const at = now - 60_000;
  const sent = (id: number, time: number) => ({ id, at: time, status: 200, name: 'Kho' });
  const title = (one: ReturnType<typeof sent>, ...among: ReturnType<typeof sent>[]) =>
    sentTitle(one, now, { isNamed: false, among });

  it('two sends within one second still get different names', () => {
    const [first, second] = [sent(1, at + 12), sent(2, at + 480)];
    expect(title(first, second)).toContain('012');
    expect(title(first, second)).not.toBe(title(second, first));
    expect(title(first, first)).toBe(title(first));
    expect(title(first)).not.toContain('012');
  });
});

describe('the pane with one side missing', () => {
  it('a compared example that was deleted says so, without suggesting sending again', async () => {
    fakeEngine({ 'history.list': () => [] });
    remember('compare kho', { left: { type: 'example', id: 'ok' }, right: { type: 'shown' } });
    render(<CompareTab tab={{ type: 'compare', id: 'kho' }} />);
    expect(await screen.findByText('One side has no response yet')).toBeVisible();
    // The open version is known first, the tree is read later.
    act(() => editDoc<'request'>('kho', { examples: [] }));
    act(() =>
      useTree.setState(({ nodes }) => ({
        nodes: { ...nodes, kho: { ...(nodes.kho as TreeNode), examples: [] } },
      })),
    );
    expect(await screen.findByText('The example being compared no longer exists')).toBeVisible();
    expect(screen.getAllByRole('button', { name: 'Send request' })).toHaveLength(1);
    expect(screen.getByRole('combobox', { name: 'Left' })).toHaveTextContent('Deleted example');
  });

  it('a failed comparison can be retried', async () => {
    let isLost = true;
    fakeEngine({
      'history.list': () => [],
      'example.compare': () => {
        if (isLost) throw new Error('mất liên lạc');
        return answers();
      },
    });
    const sent = (id: number) => ({ type: 'sent', sent: sentOf(entryOf(id)) });
    remember('compare kho', { left: sent(7), right: sent(9) });
    render(<CompareTab tab={{ type: 'compare', id: 'kho' }} />);
    const retry = await screen.findByRole('button', { name: 'Try again' });
    isLost = false;
    await userEvent.click(retry);
    expect(await screen.findByRole('heading', { name: 'Both sides match' })).toBeVisible();
    expect(screen.queryByRole('alert')).toBeNull();
  });
});

describe('comparing with the baseline after every send', () => {
  const show = (result: ComparedAnswers) => {
    const engine = fakeEngine({ 'example.compare': () => result });
    useSends.setState({ reports: { kho: answered('kho', 9) } });
    render(<BaselineTool id="kho" />);
    return engine;
  };

  it('a difference says how many places, and clicking opens the pane', async () => {
    const engine = show(answers({ count: 3 }));
    await userEvent.click(
      await screen.findByRole('button', { name: '3 differences from baseline' }),
    );
    expect(engine.paramsOf('example.compare')).toMatchObject([
      { left: { type: 'example', example: { id: 'mốc' } }, right: { type: 'report', id: 'kho' } },
    ]);
    expect(openTab).toHaveBeenLastCalledWith({ type: 'compare', id: 'kho' });
  });

  it('a truncated body is never claimed identical', async () => {
    show(answers({ form: 'cut' }));
    expect(
      await screen.findByRole('button', { name: 'Partly compared with baseline' }),
    ).toBeVisible();
    expect(screen.queryByText('Matches baseline')).toBeNull();
  });

  it('while comparing again the old message stays; only a long wait says it is comparing', async () => {
    show(answers());
    expect(await screen.findByRole('button', { name: 'Matches baseline' })).toBeVisible();
    let finish = () => {};
    fakeEngine({
      'example.compare': () => new Promise((done) => (finish = () => done(answers({ count: 2 })))),
    });
    act(() => useSends.setState({ reports: { kho: { ...answered('kho', 10), id: 'mới' } } }));
    expect(screen.getByRole('button', { name: 'Matches baseline' })).toBeVisible();
    expect(await screen.findByText('Comparing with baseline')).toBeVisible();
    expect(screen.queryByText('Matches baseline')).toBeNull();
    act(() => finish());
    expect(
      await screen.findByRole('button', { name: '2 differences from baseline' }),
    ).toBeVisible();
  });

  it('typing into the baseline example compares once after a pause', async () => {
    const engine = show(answers());
    await screen.findByRole('button', { name: 'Matches baseline' });
    for (const name of ['m', 'mố', 'mốc mới']) act(() => editExample('mốc', { name }));
    await waitFor(() => expect(engine.paramsOf('example.compare')).toHaveLength(2));
    expect(engine.paramsOf('example.compare')[1]).toMatchObject({
      left: { example: { name: 'mốc mới' } },
    });
  });

  it('a request without a baseline asks the engine nothing', () => {
    fill([exampleOf('ok')]);
    const engine = show(answers());
    expect(engine.calls).toEqual([]);
    expect(screen.queryByRole('button')).toBeNull();
  });
});
