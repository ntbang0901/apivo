import { act, render, renderHook, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { ItemContext } from '@/editor/place';
import type { CallRecord, MockDoc, MockEndpoints, MockRunning, SendReport } from '@/engine/api';
import { undoLast } from '@/features/parts/undo';
import { blankCollection, blankRequest } from '@/state/blank';
import { editDoc, useDocs } from '@/state/docs';
import { reveal, useTarget } from '@/state/reveal';
import { useSends } from '@/state/send';
import { useSession } from '@/state/session';
import { useTree } from '@/state/tree';
import { DialogHost, isDialogOpen } from '@/ui/dialogs';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { blankConfig } from '../runner/config';
import { mocks } from '.';
import { CodeSettings } from './code/CodeSettings';
import { writeCode } from './code/files';
import { MockEditor } from './editor/MockEditor';
import { CallDetail } from './log/CallDetail';
import { Filters, NO_FILTER } from './log/Filters';
import { useCalls } from './log/useCalls';
import { MocksView } from './MocksView';
import { sendsOfDay } from './make';
import { collectionEntries, datasetEntries, urlOf } from './menu';
import { newMock } from './NewMock';
import { MockResponse, useFromMock } from './ResponsePart';
import { RunMocks } from './RunOptions';
import { scenarioName } from './scenarios';
import { useMocks } from './state';

const mockDoc = (name: string, collection: string, port = 4500): MockDoc => ({
  name,
  description: '',
  collection,
  environment: null,
  port,
  cors: true,
  match: { body: false, headers: [], loose: false },
  address: null,
  scenarios: [{ name: 'mac-dinh', default: true, pins: {}, faults: { only: [] } }],
});

const collection = { id: 'kho', doc: { kind: 'collection' as const, ...blankCollection('Kho') } };
const withMock = [
  collection,
  { id: 'gia', doc: { kind: 'mock' as const, ...mockDoc('Kho giả', 'kho', 4512) } },
];

beforeEach(() => {
  useMocks.setState({ running: [], sections: {}, looking: {}, renaming: null });
  useSends.setState({ sending: {}, reports: {} });
});

// The dialog sits outside each test's tree, so an open one covers later tests.
afterEach(async () => {
  render(<DialogHost />);
  while (isDialogOpen()) await userEvent.keyboard('{Escape}');
});

const labels = () =>
  collectionEntries([{ id: 'kho', kind: 'collection', problem: null } as never]).map((entry) =>
    entry && typeof entry === 'object' && 'label' in entry ? entry.label : entry,
  );

describe('the collection menu', () => {
  it('with no mock yet, one click builds it', () => {
    fakeEngine();
    fillWorld([collection]);
    expect(labels()).toEqual(['Build mock']);
  });

  it('with a mock already it opens it, and more can still be built', () => {
    fakeEngine();
    fillWorld(withMock);
    expect(labels()).toEqual(['Open mock Kho giả', 'Build another mock']);
    expect(urlOf('gia')).toBe('http://localhost:4512');
  });
});

describe('the Mocks sidebar', () => {
  it('with nothing yet it says what mocks are for and invites building one', () => {
    fakeEngine();
    fillWorld([collection]);
    render(<MocksView />);
    expect(screen.getByText(/fake server on this machine/)).toBeVisible();
    expect(screen.getByRole('button', { name: 'Build from a collection…' })).toBeEnabled();
    expect(screen.getByRole('button', { name: 'New mock…' })).toBeEnabled();
  });

  it('with no collection it does not invite building from one, and the dialog opens on templates', async () => {
    fakeEngine();
    fillWorld([]);
    render(
      <>
        <MocksView />
        <DialogHost />
      </>,
    );
    expect(screen.queryByRole('button', { name: 'Build from a collection…' })).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'New mock…' }));
    expect(await screen.findByRole('radio', { name: 'Template' })).toBeChecked();
    // Enter builds at once, with nothing else to choose.
    await waitFor(() =>
      expect(screen.getByRole('button', { name: 'Build and run' })).toHaveFocus(),
    );
  });

  it('running a mock right on its row', async () => {
    const engine = fakeEngine();
    fillWorld(withMock);
    render(<MocksView />);
    await userEvent.click(screen.getByRole('button', { name: /^Run/ }));
    expect(engine.paramsOf('mock.start')).toEqual([{ mock: 'gia', lan: false }]);
  });
});

describe('a mock from a dataset', () => {
  const dataset = {
    id: 'ds-1',
    doc: { kind: 'dataset' as const, name: 'Cửa hàng', description: '', sources: [], views: [] },
  };
  const dialog = (
    <>
      <DialogHost />
    </>
  );

  it('choose a workspace dataset in the Data section, then build', async () => {
    const engine = fakeEngine();
    fillWorld([collection, dataset]);
    render(dialog);
    act(() => void newMock('data'));
    await userEvent.click(await screen.findByRole('radio', { name: 'Dataset' }));
    expect(screen.getByRole('dialog')).toHaveTextContent('goes into Git');
    await userEvent.click(screen.getByRole('button', { name: 'Build and run' }));
    await waitFor(() =>
      expect(engine.paramsOf('mock.make')).toEqual([{ from: { type: 'dataset', id: 'ds-1' } }]),
    );
  });

  it('with no dataset it does not ask where to take data from', async () => {
    fakeEngine();
    fillWorld([collection]);
    render(dialog);
    act(() => void newMock('data'));
    expect(await screen.findByRole('button', { name: 'Choose a file…' })).toBeVisible();
    expect(screen.queryByRole('radio', { name: 'Dataset' })).toBeNull();
  });

  it("a dataset's menu builds a mock in one click, a broken dataset is not offered", async () => {
    const engine = fakeEngine();
    fillWorld([dataset]);
    const node = useTree.getState().nodes['ds-1'];
    if (!node) throw new Error('thiếu dataset');
    const [entry] = datasetEntries([node]);
    expect(entry).toMatchObject({ label: 'Build mock' });
    render(dialog);
    act(() => (entry as { onSelect: () => void }).onSelect());
    const asked = await screen.findByRole('dialog', { name: 'Build a mock from Cửa hàng?' });
    expect(asked).toHaveTextContent('goes into Git');
    expect(engine.paramsOf('mock.make')).toEqual([]);
    await userEvent.click(within(asked).getByRole('button', { name: 'Build mock' }));
    await waitFor(() =>
      expect(engine.paramsOf('mock.make')).toEqual([{ from: { type: 'dataset', id: 'ds-1' } }]),
    );
    expect(datasetEntries([{ ...node, problem: { message: 'hỏng' } as never }])).toEqual([]);
  });
});

describe('the source of a code mock', () => {
  const dataset = {
    id: 'ds-1',
    doc: { kind: 'dataset' as const, name: 'Cửa hàng', description: '', sources: [], views: [] },
  };
  const from = (ref: string) => ({
    kind: 'dataset' as const,
    ref,
    mode: 'stateful' as const,
    hash: '',
    sync: true,
  });
  const doc = (ref: string): MockDoc => ({ ...mockDoc('Giả', 'kho'), from: from(ref) });

  it('calls the source by name without showing IDs, even when the source was deleted', () => {
    fakeEngine();
    fillWorld([dataset]);
    const { rerender } = render(<CodeSettings doc={doc('ds-1')} change={() => {}} />);
    expect(screen.getByText(/Generated from Cửa hàng\./)).toBeVisible();
    rerender(<CodeSettings doc={doc('6f1c2d3e-0000-4000-8000-1234567890ab')} change={() => {}} />);
    expect(screen.getByText(/Generated from an item that was deleted\./)).toBeVisible();
    rerender(<CodeSettings doc={doc('datasets/cua-hang.yaml')} change={() => {}} />);
    expect(screen.getByText(/Generated from datasets\/cua-hang\.yaml\./)).toBeVisible();
  });

  it('a mistyped body size is reported at once, since the mock would ignore it', () => {
    const doc = { ...mockDoc('Kho giả', 'kho'), answers: 'code' as const };
    const error = () => screen.queryByText(/^Enter a number with a unit/);
    const { rerender } = render(<CodeSettings doc={doc} change={() => {}} />);
    for (const maxBody of ['', '5mb', '200 KB', '1048576', 'Unlimited']) {
      rerender(<CodeSettings doc={{ ...doc, maxBody }} change={() => {}} />);
      expect(error()).toBeNull();
    }
    for (const maxBody of ['nhiều', '-1', '5 tb', '1.5mb']) {
      rerender(<CodeSettings doc={{ ...doc, maxBody }} change={() => {}} />);
      expect(error()).toBeVisible();
    }
  });
});

describe('run configuration', () => {
  it('pick a mock for a base address, then go back to sending for real', async () => {
    fakeEngine({ 'run.bases': () => [{ name: '{{baseUrl}}', count: 3 }] });
    fillWorld(withMock);
    const changes: unknown[] = [];
    const { rerender } = render(
      <RunMocks targets={['kho']} config={blankConfig()} onChange={(one) => changes.push(one)} />,
    );
    await userEvent.click(await screen.findByRole('combobox', { name: '{{baseUrl}}' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Mock Kho giả' }));
    const chosen = { url: '{{baseUrl}}', mock: 'gia', scenario: '' };
    expect(changes).toEqual([{ mocks: [chosen] }]);
    rerender(
      <RunMocks
        targets={['kho']}
        config={blankConfig({ mocks: [chosen] })}
        onChange={(one) => changes.push(one)}
      />,
    );
    await userEvent.click(screen.getByRole('combobox', { name: '{{baseUrl}}' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Send to the real server' }));
    expect(changes.at(-1)).toEqual({ mocks: [] });
  });
});

const report = (mark: string | null) =>
  ({
    id: 'r',
    response: { headers: mark ? [{ name: 'x-s1post-mock', value: mark, secret: false }] : [] },
  }) as unknown as SendReport;

function Shown() {
  return <p>{useFromMock('xem') ? 'có' : 'không'}</p>;
}

describe('the Mock part of a response', () => {
  it('shows only when a mock answered', () => {
    fakeEngine();
    fillWorld([]);
    useSends.setState({ reports: { xem: report(null) } });
    render(<Shown />);
    expect(screen.getByText('không')).toBeVisible();
  });

  it('says which example was picked and why', async () => {
    fakeEngine({
      'mock.call': () =>
        ({
          mock: 'gia',
          call: {
            seq: 2,
            example: { request: 'xem', example: 'v1', name: 'Còn hàng 📦' },
            scenario: 'mac-dinh',
            fault: null,
            note: 'Khớp đường dẫn và method',
            score: 120,
          },
        }) as never,
    });
    fillWorld(withMock);
    useSends.setState({ reports: { xem: report('7-2') } });
    render(<MockResponse id="xem" />);
    expect(await screen.findByText('Còn hàng 📦')).toBeVisible();
    expect(screen.getByText('Khớp đường dẫn và method')).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'View in the mock log' }));
    expect(useMocks.getState().looking.gia).toEqual({ run: 7, seq: 2 });
  });

  it('a mock running on the command line says to read the log there', () => {
    fakeEngine();
    fillWorld([]);
    useSends.setState({ reports: { xem: report('0-1') } });
    render(<MockResponse id="xem" />);
    expect(screen.getByText(/running on the command line/)).toBeVisible();
  });
});

describe('scenario names', () => {
  it.each([
    ['Kho chậm', 'kho-cham'],
    ['Đơn  lỗi 500!', 'don-loi-500'],
    ['  ', ''],
    ['a_b', 'a_b'],
  ])('"%s" becomes "%s"', (typed, name) => {
    expect(scenarioName(typed)).toBe(name);
  });
});

describe('every send of one day', () => {
  it('reads page by page until another day, without mixing them in', async () => {
    const noon = new Date(2026, 2, 10, 12).getTime();
    const send = (id: number, at: number) => ({ id, at }) as never;
    const first = Array.from({ length: 200 }, (_, n) => send(1000 - n, noon - n));
    const second = [send(10, noon - 500), send(9, noon - 24 * 3_600_000)];
    const engine = fakeEngine({
      'history.list': ({ before }) => (before === undefined ? first : second),
    });
    const ids = await sendsOfDay(noon);
    expect(ids).toHaveLength(201);
    expect(ids.at(-1)).toBe(10);
    expect(engine.paramsOf('history.list')).toEqual([{ limit: 200 }, { limit: 200, before: 801 }]);
  });
});

const counts = { total: 0, matched: 0, unmatched: 0, faulted: 0, dropped: 0, requests: {} };

const running: MockRunning = {
  mock: 'gia',
  run: 1,
  port: 4512,
  url: 'http://localhost:4512',
  lanUrl: null,
  scenario: 'mac-dinh',
  faults: null,
  busy: null,
  counts,
  problem: null,
};

const address = (method: string, path: string, examples = 1) => ({
  request: path,
  name: path,
  method,
  path,
  examples: Array.from({ length: examples }, (_, n) => ({
    id: `${path}-${n}`,
    name: 'ok',
    status: 200,
  })),
});

describe('trying a send from the mock page', () => {
  it.each([
    ['địa chỉ GET có examples', [address('POST', '/don'), address('GET', '/sach')], 'GET', '/sach'],
    ['địa chỉ duy nhất là POST', [address('POST', '/don')], 'POST', '/don'],
    [
      'bỏ qua địa chỉ chưa có examples',
      [address('GET', '/a', 0), address('PUT', '/b')],
      'PUT',
      '/b',
    ],
  ])('%s', async (_, endpoints, method, path) => {
    fakeEngine({
      'mock.endpoints': () =>
        ({ endpoints, code: [], warnings: [], problem: null }) as MockEndpoints,
    });
    fillWorld([collection, { ...(withMock[1] as (typeof withMock)[number]), open: true }]);
    useMocks.setState({ running: [running] });
    render(<MockEditor id="gia" />);
    await screen.findByRole('list', { name: 'Endpoints the mock answers' });
    await userEvent.click(screen.getByRole('button', { name: 'Try a call' }));
    const opened = Object.values(useDocs.getState().docs).find(({ doc }) => doc.kind === 'request');
    expect(opened?.doc).toMatchObject({ method, url: `http://localhost:4512${path}` });
  });
});

const line = (seq: number) => ({ seq, path: `/${seq}`, kind: 'call' }) as CallRecord;

describe('a log viewing older rows', () => {
  it('scrolling back to the top of the list misses no rows that arrived meanwhile', async () => {
    const written = [line(1)];
    const engine = fakeEngine({ 'mock.calls': () => ({ rows: [...written], more: false }) });
    const view = renderHook(({ holding }) => useCalls(1, NO_FILTER, holding), {
      initialProps: { holding: false },
    });
    await waitFor(() => expect(view.result.current.rows).toHaveLength(1));
    view.rerender({ holding: true });
    written.unshift(line(2));
    act(() => engine.emit({ type: 'mockCalls', run: 1, rows: [line(2)], counts }));
    expect(view.result.current.waiting).toBe(1);
    expect(view.result.current.rows).toHaveLength(1);
    view.rerender({ holding: false });
    await waitFor(() => expect(view.result.current.rows.map(({ seq }) => seq)).toEqual([2, 1]));
    expect(view.result.current.waiting).toBe(0);
  });
});

describe('a running log', () => {
  it('rows arriving during a reread are kept, in the right order', async () => {
    let answer = (_: { rows: CallRecord[]; more: boolean }) => {};
    const engine = fakeEngine({
      'mock.calls': () =>
        new Promise<{ rows: CallRecord[]; more: boolean }>((done) => (answer = done)),
    });
    const view = renderHook(() => useCalls(1, NO_FILTER, false));
    act(() => engine.emit({ type: 'mockCalls', run: 1, rows: [line(4)], counts }));
    // Call 3 is held slow, so it finishes after call 4.
    act(() => engine.emit({ type: 'mockCalls', run: 1, rows: [line(3)], counts }));
    await act(async () => answer({ rows: [line(2), line(1)], more: false }));
    expect(view.result.current.rows.map(({ seq }) => seq)).toEqual([4, 3, 2, 1]);
  });

  it('the time range counts back from the read, and the filter does not switch ranges by itself', async () => {
    const changes: unknown[] = [];
    const view = render(<Filters value={NO_FILTER} onChange={(one) => changes.push(one)} />);
    await userEvent.click(screen.getByRole('combobox', { name: 'Time' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Last 5 minutes' }));
    expect(changes).toEqual([{ minutes: 5 }]);
    const engine = fakeEngine({ 'mock.calls': () => ({ rows: [], more: false }) });
    const filter = { minutes: 5 };
    renderHook(() => useCalls(1, filter, false));
    const since = engine.paramsOf('mock.calls')[0]?.filter.since ?? 0;
    expect(Date.now() - since).toBeLessThan(5 * 60_000 + 5_000);
    expect(Date.now() - since).toBeGreaterThanOrEqual(5 * 60_000);
    // Clearing the filter returns to the unfiltered state, so an empty log says its own sentence.
    view.rerender(<Filters value={filter} onChange={(one) => changes.push(one)} />);
    await userEvent.click(screen.getByRole('combobox', { name: 'Time' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Any time' }));
    expect(changes.at(-1)).toBe(NO_FILTER);
  });
});

describe('details of one call', () => {
  it('the path shows accented text, masked values show only when pressed', async () => {
    const message = (value: string) => ({
      headers: [['Authorization', value]],
      body: '',
      base64: false,
      cut: false,
    });
    const engine = fakeEngine({
      'mock.call': ({ open }) =>
        ({
          hides: true,
          mock: 'gia',
          request: {},
          call: {
            ...line(1),
            method: 'GET',
            path: '/%C4%91%C6%A1n',
            detail: {
              request: message(open ? 'Bearer that' : '••••'),
              response: message('x'),
              candidates: [],
              notes: [],
            },
          },
        }) as never,
    });
    render(<CallDetail run={1} seq={1} onClose={() => {}} />);
    expect(await screen.findByText('GET /đơn')).toBeVisible();
    expect(screen.queryByText('Bearer that')).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'Show hidden values' }));
    expect(await screen.findByText('Bearer that')).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'Hide them' }));
    await waitFor(() => expect(screen.queryByText('Bearer that')).toBeNull());
    expect(engine.paramsOf('mock.call').map(({ open }) => open)).toEqual([false, true, false]);
  });
});

describe('an unsaved edit', () => {
  it("a half-edited example in the mock's collection is mentioned too, and can be saved at once", async () => {
    const engine = fakeEngine({ 'item.save': () => ({ revision: '2' }) as never });
    const request = { kind: 'request' as const, ...blankRequest({ name: 'Xem đơn' }) };
    fillWorld([
      collection,
      { ...(withMock[1] as (typeof withMock)[number]), open: true },
      { id: 'xem', doc: request, parent: 'kho', open: true },
      { id: 'ngoai', doc: { ...request, name: 'Ngoài' }, open: true },
    ]);
    useMocks.setState({ running: [running] });
    render(<MockEditor id="gia" />);
    act(() => editDoc<'request'>('ngoai', { url: '/khac' }));
    expect(screen.queryByText(/unsaved/)).toBeNull();
    act(() => editDoc<'request'>('xem', { url: '/don' }));
    expect(screen.getByText(/^Unsaved changes in "Xem đơn"/)).toBeVisible();
    // The first button is the mock's own, at the top of the page.
    await userEvent.click(screen.getAllByRole('button', { name: 'Save' }).at(-1) as HTMLElement);
    expect(engine.paramsOf('item.save').map(({ id }) => id)).toEqual(['xem']);
    await waitFor(() => expect(screen.queryByText(/unsaved/)).toBeNull());
  });
});

describe('a mock run by another program', () => {
  const elsewhere: MockRunning = { ...running, run: null, scenario: '' };

  it('looking at the window again asks which mocks are running', async () => {
    const engine = fakeEngine({ 'mock.state': () => [elsewhere] });
    useSession.setState({ workspace: { id: 'w' } as never });
    fillWorld(withMock);
    engine.calls.length = 0;
    act(() => void window.dispatchEvent(new Event('focus')));
    await waitFor(() => expect(useMocks.getState().running).toEqual([elsewhere]));
    expect(engine.paramsOf('mock.state')).toHaveLength(1);
  });

  it('the mock page does not invent call counts, scenarios or a scenario button', async () => {
    const endpoints = [address('GET', '/sach')];
    fakeEngine({
      'mock.endpoints': () =>
        ({ endpoints, code: [], warnings: [], problem: null }) as MockEndpoints,
    });
    const doc = mockDoc('Kho giả', 'kho', 4512);
    doc.scenarios.push({ name: 'cham', default: false, pins: {}, faults: { only: [] } });
    fillWorld([collection, { id: 'gia', doc: { kind: 'mock', ...doc }, open: true }]);
    useMocks.setState({ running: [elsewhere] });
    render(<MockEditor id="gia" />);
    await screen.findByRole('list', { name: 'Endpoints the mock answers' });
    expect(screen.getByText(/Another program on this machine/)).toBeVisible();
    expect(screen.queryByText(/\\d\+ calls/)).toBeNull();
    expect(screen.queryByRole('combobox', { name: 'Active scenario' })).toBeNull();
    act(() => useMocks.setState({ sections: { gia: 'scenarios' } }));
    await userEvent.click(screen.getByRole('button', { name: /^cham/ }));
    expect(screen.queryByRole('button', { name: 'Use now' })).toBeNull();
  });

  it('renaming a scenario goes through the engine, as a name a header can carry', async () => {
    const engine = fakeEngine({
      'mock.state': () => [],
      'mock.endpoints': () =>
        ({ endpoints: [], code: [], warnings: [], problem: null }) as MockEndpoints,
    });
    const doc = mockDoc('Kho giả', 'kho');
    doc.scenarios.push({ name: 'cham', default: false, pins: {}, faults: { only: [] } });
    fillWorld([collection, { id: 'gia', doc: { kind: 'mock', ...doc }, open: true }]);
    useMocks.setState({ sections: { gia: 'scenarios' }, files: { gia: 'cham.js' } });
    render(
      <>
        <MockEditor id="gia" />
        <DialogHost />
      </>,
    );
    await userEvent.click(screen.getByRole('button', { name: /^cham/ }));
    await userEvent.click(screen.getByRole('button', { name: 'Rename scenario' }));
    const field = screen.getByRole('textbox', { name: 'Scenario name' });
    expect(field).toHaveValue('cham');
    await userEvent.clear(field);
    await userEvent.type(field, 'Mac dinh');
    expect(screen.getByRole('dialog')).toHaveTextContent('A scenario already has this name');
    await userEvent.clear(field);
    await userEvent.type(field, 'Kho chậm');
    await userEvent.click(screen.getByRole('button', { name: 'Rename' }));
    await waitFor(() =>
      expect(engine.paramsOf('mock.renameScenario')).toEqual([
        { mock: 'gia', from: 'cham', to: 'kho-cham' },
      ]),
    );
    expect(useMocks.getState().files.gia).toBe('kho-cham.js');
  });

  it('keeps the keyboard on the scenario when the button it pressed goes away', async () => {
    fakeEngine({
      'mock.state': () => [],
      'mock.endpoints': () =>
        ({ endpoints: [], code: [], warnings: [], problem: null }) as MockEndpoints,
    });
    const doc = mockDoc('Kho giả', 'kho');
    doc.scenarios.push({ name: 'cham', default: false, pins: {}, faults: { only: [] } });
    fillWorld([collection, { id: 'gia', doc: { kind: 'mock', ...doc }, open: true }]);
    useMocks.setState({ sections: { gia: 'scenarios' } });
    render(<MockEditor id="gia" />);
    await userEvent.click(screen.getByRole('button', { name: /^cham/ }));
    screen.getByRole('button', { name: 'Make default' }).focus();
    await userEvent.keyboard('{Enter}');
    expect(screen.queryByRole('button', { name: 'Make default' })).toBeNull();
    expect(screen.getByRole('button', { name: /^cham/ })).toHaveFocus();
    screen.getByRole('button', { name: 'Delete scenario' }).focus();
    await userEvent.keyboard('{Enter}');
    expect(screen.getByRole('button', { name: /^mac-dinh/ })).toHaveFocus();
  });

  it('its log rereads by itself since no events come', async () => {
    const written = [line(1)];
    fakeEngine({ 'mock.calls': () => ({ rows: [...written], more: false }) });
    const view = renderHook(() => useCalls(1, NO_FILTER, false, true));
    await waitFor(() => expect(view.result.current.rows).toHaveLength(1));
    written.unshift(line(2));
    await waitFor(() => expect(view.result.current.rows.map(({ seq }) => seq)).toEqual([2, 1]), {
      timeout: 3000,
    });
  });
});

describe('unnamed things', () => {
  it('unnamed requests and examples still have text to click', async () => {
    const sach = { ...address('GET', '/sach', 0), name: '' };
    const endpoints = [{ ...sach, examples: [{ id: 'v1', name: '', status: 200 }] }];
    fakeEngine({
      'mock.endpoints': () =>
        ({ endpoints, code: [], warnings: [], problem: null }) as MockEndpoints,
    });
    const doc = mockDoc('Kho giả', 'kho');
    doc.scenarios[0] = {
      name: 'mac-dinh',
      default: true,
      pins: { '/sach': 'v1' },
      faults: { only: [] },
    };
    fillWorld([collection, { id: 'gia', doc: { kind: 'mock', ...doc }, open: true }]);
    render(<MockEditor id="gia" />);
    const list = await screen.findByRole('list', { name: 'Endpoints the mock answers' });
    expect(within(list).getByText('Untitled')).toBeVisible();
    expect(
      within(list).getByRole('combobox', { name: 'Example returned by Untitled' }),
    ).toHaveTextContent('200 · Untitled');
    act(() => useMocks.setState({ sections: { gia: 'scenarios' } }));
    expect(screen.getByText('GET /sach').closest('li')).toHaveTextContent('Untitled');
  });

  it('an unnamed collection can still be chosen to build a mock', async () => {
    fakeEngine();
    fillWorld([{ id: 'kho', doc: { kind: 'collection', ...blankCollection('') } }]);
    render(<DialogHost />);
    act(() => void newMock());
    const picker = await screen.findByRole('combobox', { name: 'Collection with examples' });
    expect(picker).toHaveTextContent('Untitled');
  });
});

describe('a mock answering with code', () => {
  const coded = (scenarios: MockDoc['scenarios'], helpers: MockDoc['helpers'] = []) => {
    const doc = { ...mockDoc('Kho giả', 'kho'), answers: 'code' as const, scenarios, helpers };
    fillWorld([collection, { id: 'gia', doc: { kind: 'mock', ...doc }, open: true }]);
    return () => useDocs.getState().docs.gia?.doc as MockDoc;
  };
  const scenario = (name: string, code: string | null, isDefault = false) =>
    ({ name, default: isDefault, pins: {}, faults: { only: [] }, code }) as never;
  const answers = {
    'mock.endpoints': () =>
      ({ endpoints: [], code: [], warnings: [], problem: null }) as MockEndpoints,
    'mock.files': () => [],
  };

  it('undoing a delete restores only the deleted file, not old versions of others', async () => {
    fakeEngine(answers);
    const now = coded(
      [scenario('default', '1', true), scenario('khac', '2')],
      [
        { name: 'a', code: 'a cũ' },
        { name: 'b', code: 'b' },
      ],
    );
    useMocks.setState({ sections: { gia: 'code' } });
    render(<MockEditor id="gia" />);
    await userEvent.click(await screen.findByRole('button', { name: 'Delete lib/b.js' }));
    act(() => writeCode('gia', 'lib/a.js', 'a mới'));
    await act(undoLast);
    expect(now().helpers).toEqual([
      { name: 'a', code: 'a mới' },
      { name: 'b', code: 'b' },
    ]);

    act(() => useMocks.setState({ sections: { gia: 'scenarios' } }));
    await userEvent.click(screen.getByRole('button', { name: 'Delete scenario' }));
    expect(now().scenarios).toMatchObject([{ name: 'khac', default: true }]);
    act(() => writeCode('gia', 'khac.js', '2 mới'));
    await act(undoLast);
    expect(now().scenarios).toMatchObject([
      { name: 'default', default: true, code: '1' },
      { name: 'khac', default: false, code: '2 mới' },
    ]);
  });

  it('an unreadable file says so instead of opening an empty pane to overwrite it', async () => {
    fakeEngine(answers);
    const now = coded([scenario('default', null, true)]);
    useMocks.setState({ sections: { gia: 'code' } });
    render(<MockEditor id="gia" />);
    expect(await screen.findByText("Couldn't read default.js")).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Insert' })).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'Start over' }));
    expect(now().scenarios[0]?.code).toContain('module.exports');
  });

  it('going to a place in code opens that file, and other places in a scenario open the Scenarios section', async () => {
    fakeEngine(answers);
    const lib = [{ name: 'gia', code: 'const tim = 1;' }];
    coded([scenario('default', 'const a = 1;', true), scenario('khac', 'const b = 2;')], lib);
    render(
      <ItemContext value="gia">
        <MockEditor id="gia" />
      </ItemContext>,
    );
    const go = (pointer: string) =>
      act(() => reveal({ id: 'gia', pointer, from: 6, to: 9, focus: true }));
    go('/helpers/0/code');
    expect(await screen.findByRole('textbox', { name: 'Code of lib/gia.js' })).toHaveTextContent(
      'const tim = 1;',
    );
    await waitFor(() => expect(useTarget.getState().target).toBeNull());
    go('/scenarios/1/code');
    expect(await screen.findByRole('textbox', { name: 'Code of khac.js' })).toHaveTextContent(
      'const b = 2;',
    );
    go('/scenarios/1/faults/only/0');
    expect(await screen.findByRole('heading', { name: 'khac' })).toBeVisible();
  });

  it('the add scenario box says which file the name becomes', async () => {
    fakeEngine(answers);
    const now = coded([scenario('default', '1', true)]);
    useMocks.setState({ sections: { gia: 'scenarios' } });
    render(
      <>
        <MockEditor id="gia" />
        <DialogHost />
      </>,
    );
    await userEvent.click(screen.getByRole('button', { name: 'Add scenario' }));
    const box = screen.getByRole('textbox', { name: 'Scenario name' });
    await userEvent.type(box, '!!');
    expect(screen.getByText('Use at least one letter or digit')).toBeVisible();
    await userEvent.clear(box);
    await userEvent.type(box, `Đủ hàng ${'x'.repeat(200)}`);
    expect(screen.getByText(/^Becomes the file du-hang-x+\.js$/)).toBeVisible();
    await userEvent.keyboard('{Enter}');
    expect(now().scenarios[1]?.name.length).toBeLessThanOrEqual(90);
  });

  it('a failed state read offers a retry', async () => {
    let isBroken = true;
    fakeEngine({
      ...answers,
      'mock.states': () => {
        if (isBroken) throw new Error('mất liên lạc');
        return { sessions: [], session: '', values: {} };
      },
    });
    coded([scenario('default', '1', true)]);
    useMocks.setState({ sections: { gia: 'state' } });
    render(<MockEditor id="gia" />);
    expect(await screen.findByText(/mất liên lạc/i)).toBeVisible();
    isBroken = false;
    await userEvent.click(screen.getByRole('button', { name: 'Try again' }));
    expect(await screen.findByText('No state yet')).toBeVisible();
  });
});

it('offers enough places for users to reach a mock', () => {
  expect(mocks.commands?.map(({ id }) => id)).toEqual(['mock.new', 'mock.toggle', 'mock.stopAll']);
  expect(mocks.sendMenus?.[0]?.entries([])).toEqual([]);
});
