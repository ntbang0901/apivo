import { create } from 'zustand';
import type { FileChange, GitStatus } from '@/engine/api';
import { call, EngineError, errorMessage, whileHere } from '@/engine/client';
import { useFileStamp } from '@/features/parts/fileStamp';
import { t } from '@/i18n';
import { onEngine } from '@/state/events';
import { useSession } from '@/state/session';

export type Step =
  'init' | 'commit' | 'pull' | 'push' | 'fetch' | 'switch' | 'discard' | 'merge' | 'branch';

/** Một việc git vừa hỏng. `trouble` cho biết nên đưa nút làm tiếp nào. */
export interface Problem {
  /** `null` khi hỏng lúc đọc trạng thái. */
  step: Step | null;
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
  /** An open dialog already shows what went wrong, so a notice would say it twice. */
  isTold: boolean;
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
  isTold: false,
  job: null,
  toggled: [],
  message: '',
  reads: 0,
};

export const useGit = create<GitState>(() => ({ ...CLEAR }));

export const problemOf = (title: string, error: unknown, step: Step | null = null): Problem => {
  const detail = error instanceof EngineError ? error.detail : null;
  const trouble =
    detail && typeof detail === 'object' && !Array.isArray(detail) ? detail.trouble : null;
  return {
    step,
    title,
    message: errorMessage(error),
    trouble: typeof trouble === 'string' ? trouble : null,
  };
};

const PASSING = ['Network', 'Slow', 'Locked', 'Stopped'];

/** Để lần sau làm lại là được: mất mạng, có lệnh git khác đang chạy, hoặc người dùng tự dừng. */
export const isPassing = ({ trouble }: Problem): boolean => PASSING.includes(trouble ?? '');

/**
 * File do app ghi được chọn sẵn. File khác trong thư mục thì không, và file đang hỏng cũng không: gửi
 * nó đi là làm hỏng luôn máy của đồng nghiệp.
 */
export const isPicked = (
  { key, action, own, unreadable }: FileChange,
  toggled: string[],
): boolean => action !== 'conflict' && (own && !unreadable) !== toggled.includes(key);

export const pickedChanges = (): FileChange[] => {
  const { status, toggled } = useGit.getState();
  return (status?.changes ?? []).filter((change) => isPicked(change, toggled));
};

let reading: Promise<void> | null = null;
let next: Promise<void> | null = null;

/**
 * Đọc lại trạng thái. Lần đang chạy có thể đã bắt đầu trước việc vừa xong nên không tính: phải đợi
 * lần sau nó, và gọi dồn dập thì mọi nơi chung một lần sau đó.
 */
export function refresh(): Promise<void> {
  if (useSession.getState().phase !== 'open') return Promise.resolve();
  if (!reading) {
    reading = read().finally(() => {
      reading = null;
    });
    return reading;
  }
  next ??= reading.then(() => {
    next = null;
    return refresh();
  });
  return next;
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
      problem: problem?.step === null ? null : problem,
    }));
  } catch (error) {
    if (here()) useGit.setState({ problem: problemOf(t('Could not read Git'), error) });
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
  useFileStamp.subscribe(refreshSoon);
  window.addEventListener('focus', refreshSoon);
  useSession.subscribe(({ workspace, phase }, before) => {
    if (workspace?.id !== before.workspace?.id) useGit.setState({ ...CLEAR });
    if (phase === 'open' && (before.phase !== 'open' || workspace?.id !== before.workspace?.id)) {
      refreshSoon();
    }
  });
  if (useSession.getState().phase === 'open') refreshSoon();
}
