import { create } from 'zustand';
import type { FileChange, GitStatus } from '@/engine/api';
import { call, EngineError, errorMessage, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { onEngine } from '@/state/events';
import { useSession } from '@/state/session';

export type Step = 'init' | 'commit' | 'pull' | 'push' | 'fetch' | 'switch' | 'discard' | 'merge';

/** Một việc git vừa hỏng. `trouble` cho biết nên đưa nút làm tiếp nào. */
export interface Problem {
  title: string;
  message: string;
  trouble: string | null;
}

interface GitState {
  /** `null` khi chưa đọc xong lần đầu. */
  status: GitStatus | null;
  problem: Problem | null;
  /** Việc đang chạy, mỗi lúc một việc. */
  busy: Step | null;
  /** Tên để dừng việc đang chạy, với những việc phải gọi ra ngoài. */
  job: string | null;
  /** Những mục người dùng đã đổi so với lựa chọn sẵn. */
  toggled: string[];
  message: string;
  /** Tăng sau mỗi lần đọc trạng thái, để các tab đang mở đọc lại nội dung. */
  reads: number;
}

const CLEAR: GitState = {
  status: null,
  problem: null,
  busy: null,
  job: null,
  toggled: [],
  message: '',
  reads: 0,
};

export const useGit = create<GitState>(() => ({ ...CLEAR }));

export const problemOf = (title: string, error: unknown): Problem => {
  const detail = error instanceof EngineError ? error.detail : null;
  const trouble =
    detail && typeof detail === 'object' && !Array.isArray(detail) ? detail.trouble : null;
  return {
    title,
    message: errorMessage(error),
    trouble: typeof trouble === 'string' ? trouble : null,
  };
};

/** File do app ghi được chọn sẵn, file khác trong thư mục thì không. */
export const isPicked = (change: FileChange, toggled: string[]): boolean =>
  change.action !== 'conflict' && change.own !== toggled.includes(change.key);

export const pickedChanges = (): FileChange[] => {
  const { status, toggled } = useGit.getState();
  return (status?.changes ?? []).filter((change) => isPicked(change, toggled));
};

let reading: Promise<void> | null = null;
let again = false;

/** Đọc lại trạng thái. Gọi dồn dập thì chỉ đọc thêm đúng một lần sau lần đang chạy. */
export function refresh(): Promise<void> {
  if (useSession.getState().phase !== 'open') return Promise.resolve();
  if (reading) {
    again = true;
    return reading;
  }
  reading = read().finally(() => {
    reading = null;
    if (!again) return;
    again = false;
    void refresh();
  });
  return reading;
}

async function read(): Promise<void> {
  const here = whileHere();
  try {
    const status = await call('git.status');
    if (!here()) return;
    const keys = new Set(status.changes.map(({ key }) => key));
    useGit.setState(({ toggled, problem, reads }) => ({
      status,
      reads: reads + 1,
      toggled: toggled.filter((key) => keys.has(key)),
      // Lỗi đọc trạng thái hết thì thôi báo, lỗi của một việc người dùng làm thì giữ.
      problem: problem?.title === t('Chưa đọc được Git') ? null : problem,
    }));
  } catch (error) {
    if (here()) useGit.setState({ problem: problemOf(t('Chưa đọc được Git'), error) });
  }
}

const SETTLE = 400;
let timer: ReturnType<typeof setTimeout> | undefined;

/** File đổi liền mấy cái thì đợi yên rồi mới hỏi git. */
export function refreshSoon(): void {
  clearTimeout(timer);
  timer = setTimeout(() => void refresh(), SETTLE);
}

let started = false;

/** Theo dõi những gì làm trạng thái cũ đi: file đổi, đổi workspace, người dùng vừa quay lại cửa sổ. */
export function watchGit(): void {
  if (started) return;
  started = true;
  onEngine('itemsChanged', refreshSoon);
  onEngine('workspaceChanged', refreshSoon);
  window.addEventListener('focus', refreshSoon);
  useSession.subscribe(({ workspace, phase }, before) => {
    if (workspace?.id !== before.workspace?.id) useGit.setState({ ...CLEAR });
    if (phase === 'open' && (before.phase !== 'open' || workspace?.id !== before.workspace?.id)) {
      refreshSoon();
    }
  });
  if (useSession.getState().phase === 'open') refreshSoon();
}
