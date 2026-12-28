import { create } from 'zustand';
import type { ScanPlace, ScanReport } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { onEngine } from '@/state/events';
import { toast, toastError } from '@/ui/toast';

interface Page {
  report: ScanReport | null;
  problem: string | null;
  /** Lần quét đang chạy. */
  job: string | null;
  /** Đang xem lịch sử Git chứ không phải file. */
  isHistory: boolean;
  /** `workspace` là ID. */
  progress: { done: number; total: number; workspace: string } | null;
  /** Những workspace lần quét vừa rồi không mở được. */
  failed: string[];
  /** Chỗ của những giá trị đang mở ra xem. */
  places: Record<string, ScanPlace[]>;
  /** Đang cất, có thể lâu khi chọn hàng trăm giá trị. */
  isKeeping: boolean;
}

export const useScanPage = create<Page>(() => ({
  report: null,
  problem: null,
  job: null,
  isHistory: false,
  progress: null,
  failed: [],
  places: {},
  isKeeping: false,
}));

/** Tên để hiện của một workspace trong kết quả quét. */
export const nameOfWorkspace = (id: string): string =>
  useScanPage.getState().report?.workspaces.find((one) => one.id === id)?.name ?? '';

/** Mọi chỗ đang giữ giá trị này. Khu nháp mang tên theo ngôn ngữ đang chọn. */
export async function placesOf(key: string): Promise<ScanPlace[]> {
  const places = await call('scan.places', { key });
  return places.map((place) => ({
    ...place,
    workspaceName: nameOfWorkspace(place.workspace) || place.workspaceName,
  }));
}

export async function readPlaces(key: string): Promise<void> {
  try {
    const found = await placesOf(key);
    useScanPage.setState(({ places }) => ({ places: { ...places, [key]: found } }));
  } catch (error) {
    toastError(t("Couldn't read the places"), error);
  }
}

export function closePlaces(key: string): void {
  useScanPage.setState(({ places: { [key]: _, ...places } }) => ({ places }));
}

export async function readReport(): Promise<void> {
  try {
    const { values, workspaces } = await call('scan.list');
    const named = workspaces.map((one) =>
      one.scratch ? { ...one, name: t('Scratch space') } : one,
    );
    useScanPage.setState({ report: { values, workspaces: named }, problem: null });
    await Promise.all(Object.keys(useScanPage.getState().places).map(readPlaces));
  } catch (error) {
    useScanPage.setState({ problem: errorMessage(error) });
  }
}

/** Mỗi lúc một việc quét. */
async function running(isHistory: boolean, work: (job: string) => Promise<void>): Promise<void> {
  if (useScanPage.getState().job) return;
  const job = crypto.randomUUID();
  useScanPage.setState({ job, isHistory, progress: null, failed: [] });
  try {
    await work(job);
  } catch (error) {
    toastError(t("Couldn't scan"), error);
  } finally {
    useScanPage.setState({ job: null, progress: null });
  }
  await readReport();
}

export const runScan = (): Promise<void> =>
  running(false, async (job) => {
    const summary = await call('scan.run', { job });
    useScanPage.setState({ failed: summary.failed });
    if (summary.stopped)
      toast(t('Scan stopped. Workspaces not reached keep their earlier results.'));
  });

export const searchHistory = (): Promise<void> =>
  running(true, async (job) => {
    const { workspaces, found, failed, stopped } = await call('scan.history', { job });
    useScanPage.setState({ failed });
    if (stopped) toast(t('Stopped before the whole history was read'), { kind: 'warn' });
    else if (!workspaces && !failed.length) toast(t('No workspace is in Git'));
    else if (found) {
      toast(t('Found {count} {count:value|values} that had been committed', { count: found }), {
        kind: 'warn',
      });
    } else toast(t('No secrets found in Git history'), { kind: 'ok' });
  });

export async function stopScan(): Promise<void> {
  const { job } = useScanPage.getState();
  if (!job) return;
  await call('scan.stop', { job }).catch((error) => toastError(t("Couldn't stop the scan"), error));
}

export function watchScanPage(): void {
  onEngine('scanProgress', ({ job, done, total, workspace }) => {
    if (useScanPage.getState().job === job) {
      useScanPage.setState({ progress: { done, total, workspace } });
    }
  });
  onEngine('scanChanged', () => {
    // Trang chưa mở lần nào thì chưa cần đọc.
    if (useScanPage.getState().report) void readReport();
  });
}
