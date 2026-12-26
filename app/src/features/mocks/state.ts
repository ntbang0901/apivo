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

export type MockSection = 'addresses' | 'scenarios' | 'log' | 'runs' | 'settings';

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
}>(() => ({ running: [], sections: {}, looking: {}, renaming: null }));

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

/** Mở trang mock ở dòng nhật ký của một lời gọi. */
export function showCall(mock: string, run: number, seq: number): void {
  look(mock, { run, seq });
  showSection(mock, 'log');
  openItem(mock);
}

export async function startMock(mock: string, lan = false): Promise<void> {
  const running = await attempt(t('Chưa chạy được mock'), () => call('mock.start', { mock, lan }));
  if (!running) return;
  // Lần chạy mới thì xem nhật ký của nó.
  look(mock, { run: running.run, seq: null });
  // Trang mock đang mở đã có dải báo nói việc này.
  if (running.busy && activeItem() !== mock) {
    const { port, holder } = running.busy;
    toast(
      holder
        ? t('Cổng {port} đang bị {holder} dùng nên mock chạy ở {actual}', {
            port,
            holder,
            actual: running.port,
          })
        : t('Cổng {port} đang bận nên mock chạy ở {actual}', { port, actual: running.port }),
      { kind: 'warn', timeout: 8_000 },
    );
  }
  await refresh();
}

export async function stopMock(mock: string): Promise<void> {
  await attempt(t('Chưa dừng được mock'), () => call('mock.stop', { mock }));
  await refresh();
}

export const toggleMock = (mock: string): Promise<void> =>
  runningMock(mock) ? stopMock(mock) : startMock(mock);

export async function useScenario(mock: string, scenario: string): Promise<void> {
  // Mock chạy theo bản đã lưu, nên kịch bản vừa thêm hay vừa sửa phải lưu rồi mới dùng được.
  if (docOf(mock)?.dirty && (await save(mock)) === null) return;
  await attempt(t('Chưa đổi được kịch bản'), () => call('mock.use', { mock, scenario }));
  await refresh();
}

export const copyUrl = (url: string): Promise<void> => copyText(url, t('Đã chép URL'), url);

/** Request nháp gọi thẳng vào mock, để thử ngay. */
export function openRequestTo(url: string, method = 'GET'): void {
  openNewRequest({ method, url });
}

export const mockIds = (): string[] => useTree.getState().mocks;

// Mock của dòng lệnh không báo tin gì cho app, nên hỏi lại khi cửa sổ được nhìn tới.
window.addEventListener('focus', () => void refresh());
onEngine('mocksChanged', () => void refresh());
onEngine('resync', () => void refresh());
onEngine('mockCalls', ({ run, counts }) => {
  useMocks.setState(({ running }) => ({
    running: running.map((one) => (one.run === run ? { ...one, counts } : one)),
  }));
});
useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  useMocks.setState({ running: [], sections: {}, looking: {}, renaming: null });
  if (workspace) void refresh();
});
