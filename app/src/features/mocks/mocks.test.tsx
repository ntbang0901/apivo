import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { MockDoc, SendReport } from '@/engine/api';
import { blankCollection } from '@/state/blank';
import { useSends } from '@/state/send';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { blankConfig } from '../runner/config';
import { mocks } from '.';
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

it('góp đủ chỗ cho người dùng tới được mock', () => {
  expect(mocks.commands?.map(({ id }) => id)).toEqual(['mock.new', 'mock.toggle', 'mock.stopAll']);
  expect(mocks.sendMenus?.[0]?.entries([])).toEqual([]);
});
