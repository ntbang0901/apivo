import { act, render, renderHook, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { CallRecord, MockDoc, MockEndpoints, MockRunning, SendReport } from '@/engine/api';
import { blankCollection } from '@/state/blank';
import { useDocs } from '@/state/docs';
import { useSends } from '@/state/send';
import { useSession } from '@/state/session';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { blankConfig } from '../runner/config';
import { mocks } from '.';
import { MockEditor } from './editor/MockEditor';
import { NO_FILTER } from './log/Filters';
import { useCalls } from './log/useCalls';
import { MocksView } from './MocksView';
import { sendsOfDay } from './make';
import { collectionEntries, urlOf } from './menu';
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

const labels = () =>
  collectionEntries([{ id: 'kho', kind: 'collection', problem: null } as never]).map((entry) =>
    entry && typeof entry === 'object' && 'label' in entry ? entry.label : entry,
  );

describe('menu của collection', () => {
  it('chưa có mock thì chỉ một lần bấm là dựng', () => {
    fakeEngine();
    fillWorld([collection]);
    expect(labels()).toEqual(['Dựng mock']);
  });

  it('có mock rồi thì mở nó, và vẫn dựng thêm được', () => {
    fakeEngine();
    fillWorld(withMock);
    expect(labels()).toEqual(['Mở mock Kho giả', 'Dựng thêm mock']);
    expect(urlOf('gia')).toBe('http://localhost:4512');
  });
});

describe('thanh bên Mock', () => {
  it('chưa có gì thì nói mock để làm gì và mời dựng', () => {
    fakeEngine();
    fillWorld([collection]);
    render(<MocksView />);
    expect(screen.getByText(/server giả trên máy này/)).toBeVisible();
    expect(screen.getByRole('button', { name: 'Dựng từ collection…' })).toBeEnabled();
    expect(screen.getByRole('button', { name: 'Mock mới…' })).toBeEnabled();
  });

  it('chạy mock ngay trên dòng của nó', async () => {
    const engine = fakeEngine();
    fillWorld(withMock);
    render(<MocksView />);
    await userEvent.click(screen.getByRole('button', { name: /^Chạy/ }));
    expect(engine.paramsOf('mock.start')).toEqual([{ mock: 'gia', lan: false }]);
  });
});

describe('cấu hình lần chạy', () => {
  it('chọn mock cho một địa chỉ gốc, rồi trả về gửi thật', async () => {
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
    await userEvent.click(await screen.findByRole('option', { name: 'Gửi thật' }));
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

describe('phần Mock của response', () => {
  it('chỉ hiện khi response do mock trả', () => {
    fakeEngine();
    fillWorld([]);
    useSends.setState({ reports: { xem: report(null) } });
    render(<Shown />);
    expect(screen.getByText('không')).toBeVisible();
  });

  it('nói ví dụ nào đã được chọn và vì sao', async () => {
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
    await userEvent.click(screen.getByRole('button', { name: 'Xem trong log của mock' }));
    expect(useMocks.getState().looking.gia).toEqual({ run: 7, seq: 2 });
  });

  it('mock chạy ở dòng lệnh thì nói xem nhật ký ở đó', () => {
    fakeEngine();
    fillWorld([]);
    useSends.setState({ reports: { xem: report('0-1') } });
    render(<MockResponse id="xem" />);
    expect(screen.getByText(/chạy ở dòng lệnh/)).toBeVisible();
  });
});

describe('tên kịch bản', () => {
  it.each([
    ['Kho chậm', 'kho-cham'],
    ['Đơn  lỗi 500!', 'don-loi-500'],
    ['  ', ''],
    ['a_b', 'a_b'],
  ])('"%s" thành "%s"', (typed, name) => {
    expect(scenarioName(typed)).toBe(name);
  });
});

describe('mọi lần gửi trong một ngày', () => {
  it('đọc từng trang tới khi qua ngày khác, không lấy lẫn ngày khác', async () => {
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

describe('gửi thử từ trang mock', () => {
  it.each([
    ['địa chỉ GET có ví dụ', [address('POST', '/don'), address('GET', '/sach')], 'GET', '/sach'],
    ['địa chỉ duy nhất là POST', [address('POST', '/don')], 'POST', '/don'],
    ['bỏ qua địa chỉ chưa có ví dụ', [address('GET', '/a', 0), address('PUT', '/b')], 'PUT', '/b'],
  ])('%s', async (_, endpoints, method, path) => {
    fakeEngine({
      'mock.endpoints': () => ({ endpoints, warnings: [], problem: null }) as MockEndpoints,
    });
    fillWorld([collection, { ...(withMock[1] as (typeof withMock)[number]), open: true }]);
    useMocks.setState({ running: [running] });
    render(<MockEditor id="gia" />);
    await screen.findByRole('list', { name: 'Địa chỉ mock trả lời' });
    await userEvent.click(screen.getByRole('button', { name: 'Gửi thử' }));
    const opened = Object.values(useDocs.getState().docs).find(({ doc }) => doc.kind === 'request');
    expect(opened?.doc).toMatchObject({ method, url: `http://localhost:4512${path}` });
  });
});

const line = (seq: number) => ({ seq, path: `/${seq}`, kind: 'call' }) as CallRecord;

describe('nhật ký đang xem dòng cũ', () => {
  it('trở lại đầu danh sách bằng cách cuộn thì dòng tới lúc đó không bị hụt', async () => {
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

describe('mock do chương trình khác chạy', () => {
  const elsewhere: MockRunning = { ...running, run: null, scenario: '' };

  it('cửa sổ được nhìn lại thì hỏi xem mock nào đang chạy', async () => {
    const engine = fakeEngine({ 'mock.state': () => [elsewhere] });
    useSession.setState({ workspace: { id: 'w' } as never });
    fillWorld(withMock);
    engine.calls.length = 0;
    act(() => void window.dispatchEvent(new Event('focus')));
    await waitFor(() => expect(useMocks.getState().running).toEqual([elsewhere]));
    expect(engine.paramsOf('mock.state')).toHaveLength(1);
  });

  it('trang mock không bịa số lần gọi, kịch bản và nút đổi kịch bản', async () => {
    const endpoints = [address('GET', '/sach')];
    fakeEngine({
      'mock.endpoints': () => ({ endpoints, warnings: [], problem: null }) as MockEndpoints,
    });
    const doc = mockDoc('Kho giả', 'kho', 4512);
    doc.scenarios.push({ name: 'cham', default: false, pins: {}, faults: { only: [] } });
    fillWorld([collection, { id: 'gia', doc: { kind: 'mock', ...doc }, open: true }]);
    useMocks.setState({ running: [elsewhere] });
    render(<MockEditor id="gia" />);
    await screen.findByRole('list', { name: 'Địa chỉ mock trả lời' });
    expect(screen.getByText(/chương trình khác trên máy/)).toBeVisible();
    expect(screen.queryByText(/\d+ lần gọi/)).toBeNull();
    expect(screen.queryByRole('combobox', { name: 'Kịch bản đang dùng' })).toBeNull();
    act(() => useMocks.setState({ sections: { gia: 'scenarios' } }));
    await userEvent.click(screen.getByRole('button', { name: /^cham/ }));
    expect(screen.queryByRole('button', { name: 'Dùng ngay' })).toBeNull();
  });

  it('log của nó tự đọc lại vì không có tin báo về', async () => {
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

it('góp đủ chỗ cho người dùng tới được mock', () => {
  expect(mocks.commands?.map(({ id }) => id)).toEqual(['mock.new', 'mock.toggle', 'mock.stopAll']);
  expect(mocks.sendMenus?.[0]?.entries([])).toEqual([]);
});
