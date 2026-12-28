import { create } from 'zustand';
import type { MockRunning } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { save } from '@/shell/saving';
import { docOf } from '@/state/docs';
import { onEngine } from '@/state/events';
import { useSession } from '@/state/session';
import { activeItem, openItem, openNewRequest } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { copyText } from '@/ui/copy';
import { toast } from '@/ui/toast';
import { scenarioFile } from './code/files';

export type MockSection =
  'addresses' | 'code' | 'state' | 'scenarios' | 'log' | 'runs' | 'settings';

/** Lần chạy đang xem nhật ký, và lời gọi đang chọn trong đó. */
export interface Looking {
  run: number | null;
  seq: number | null;
}

export const useMocks = create<{
  running: MockRunning[];
  sections: Record<string, MockSection>;
  looking: Record<string, Looking>;
  /** Mock đang được đổi tên ở thanh bên. */
  renaming: string | null;
  /** File code đang mở của mỗi mock. */
  files: Record<string, string>;
  /** Dòng cần đưa mắt tới trong khung code, bỏ đi khi đã tới. */
  line: { mock: string; line: number } | null;
  /** Lần chạy đã qua đang được xem state. */
  stateRuns: Record<string, number>;
}>(() => ({
  running: [],
  sections: {},
  looking: {},
  renaming: null,
  files: {},
  line: null,
  stateRuns: {},
}));

export async function refresh(): Promise<void> {
  if (!useSession.getState().workspace) return;
  const isHere = whileHere();
  try {
    const running = await call('mock.state', {});
    if (isHere()) useMocks.setState({ running });
  } catch {
    // Danh sách đang có vẫn dùng được, và lần báo sau hay lần nhìn lại cửa sổ sẽ hỏi lại.
  }
}

export const useRunningMock = (mock: string): MockRunning | undefined =>
  useMocks(({ running }) => running.find((one) => one.mock === mock));

export const runningMock = (mock: string): MockRunning | undefined =>
  useMocks.getState().running.find((one) => one.mock === mock);

export function showSection(mock: string, section: MockSection): void {
  useMocks.setState(({ sections }) => ({ sections: { ...sections, [mock]: section } }));
}

export function look(mock: string, some: Partial<Looking>): void {
  useMocks.setState(({ looking }) => ({
    looking: { ...looking, [mock]: { run: null, seq: null, ...looking[mock], ...some } },
  }));
}

/** Mở mục Code ở một file, và ở một dòng khi biết. */
export function showCode(mock: string, file: string, line?: number): void {
  useMocks.setState((state) => ({
    files: { ...state.files, [mock]: file },
    line: line ? { mock, line } : state.line,
  }));
  showSection(mock, 'code');
}

export function showState(mock: string, run: number | null): void {
  useMocks.setState(({ stateRuns }) => {
    const { [mock]: _, ...others } = stateRuns;
    return { stateRuns: run === null ? others : { ...others, [mock]: run } };
  });
  showSection(mock, 'state');
}

/** Gọi thử một địa chỉ của mock, chạy nó trước khi chưa chạy. */
export async function trySend(mock: string, method: string, path: string): Promise<void> {
  if (!runningMock(mock)) await startMock(mock);
  const url = runningMock(mock)?.url;
  if (url) openRequestTo(`${url}${path}`, /^[A-Z]+$/.test(method) ? method : 'GET');
}

/** Mở trang mock ở dòng nhật ký của một lời gọi. */
export function showCall(mock: string, run: number, seq: number): void {
  look(mock, { run, seq });
  showSection(mock, 'log');
  openItem(mock);
}

export async function startMock(mock: string, lan = false): Promise<void> {
  const running = await attempt(t('Could not run the mock'), () =>
    call('mock.start', { mock, lan }),
  );
  if (!running) return;
  // Lần chạy mới thì xem nhật ký của nó.
  look(mock, { run: running.run, seq: null });
  // Trang mock đang mở đã có dải báo nói việc này.
  if (running.busy && activeItem() !== mock) {
    const { port, holder } = running.busy;
    toast(
      holder
        ? t('Port {port} is used by {holder}, so the mock runs on {actual}', {
            port,
            holder,
            actual: running.port,
          })
        : t('Port {port} is busy, so the mock runs on {actual}', { port, actual: running.port }),
      { kind: 'warn', timeout: 8_000 },
    );
  }
  await refresh();
}

export async function stopMock(mock: string): Promise<void> {
  await attempt(t('Could not stop the mock'), () => call('mock.stop', { mock }));
  await refresh();
}

export const toggleMock = (mock: string): Promise<void> =>
  runningMock(mock) ? stopMock(mock) : startMock(mock);

export async function useScenario(mock: string, scenario: string): Promise<void> {
  // Mock chạy theo bản đã lưu, nên kịch bản vừa thêm hay vừa sửa phải lưu rồi mới dùng được.
  if (docOf(mock)?.dirty && (await save(mock)) === null) return;
  await attempt(t('Could not switch the scenario'), () => call('mock.use', { mock, scenario }));
  await refresh();
}

/** Renaming writes the file, so pending edits have to reach it first. `true` once renamed. */
export async function renameScenario(mock: string, from: string, to: string): Promise<boolean> {
  if (docOf(mock)?.dirty && (await save(mock)) === null) return false;
  const done = await attempt(t('Could not rename the scenario'), async () => {
    await call('mock.renameScenario', { mock, from, to });
    return true;
  });
  if (!done) return false;
  useMocks.setState(({ files }) =>
    files[mock] === scenarioFile(from) ? { files: { ...files, [mock]: scenarioFile(to) } } : {},
  );
  await refresh();
  return true;
}

export const copyUrl = (url: string): Promise<void> => copyText(url, t('URL copied'), url);

/** Request nháp gọi thẳng vào mock, để thử ngay. */
export function openRequestTo(url: string, method = 'GET'): void {
  openNewRequest({ method, url });
}

export const mockIds = (): string[] => useTree.getState().mocks;

// Mock của dòng lệnh không báo tin gì cho app, nên hỏi lại khi cửa sổ được nhìn tới.
window.addEventListener('focus', () => void refresh());
onEngine('mocksChanged', () => void refresh());
onEngine('resync', () => void refresh());
onEngine('mockCalls', ({ run, rows, counts }) => {
  // Code hỏng ở lần gọi đầu thì không có tin nào khác báo.
  if (rows.some((row) => row.kind === 'script' && row.method === 'error')) void refresh();
  useMocks.setState(({ running }) => ({
    running: running.map((one) => (one.run === run ? { ...one, counts } : one)),
  }));
});
useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  useMocks.setState({
    running: [],
    sections: {},
    looking: {},
    renaming: null,
    files: {},
    line: null,
    stateRuns: {},
  });
  if (workspace) void refresh();
});
