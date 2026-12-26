import type { FileChange, GitStatus } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { historyMoved } from '@/features/parts/historyStamp';
import { saveFirst } from '@/features/parts/saveFirst';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { contributions } from '@/shell/registry';
import { openTab } from '@/state/tabs';
import { confirm } from '@/ui/dialogs';
import { toast, toastError } from '@/ui/toast';
import { pickedChanges, problemOf, refresh, type Step, useGit } from './state';
import { suggestion } from './suggestion';

/**
 * Chạy một việc git, mỗi lúc một việc. Hỏng thì lời báo nằm lại trong khung Git kèm cách làm tiếp.
 * `null` khi hỏng, hoặc khi đang có việc khác.
 */
export async function during<T>(
  step: Step,
  failed: string,
  work: (job: string) => Promise<T>,
): Promise<{ value: T } | null> {
  if (useGit.getState().busy) return null;
  const job = crypto.randomUUID();
  const here = whileHere();
  useGit.setState({ busy: step, job, problem: null });
  try {
    const value = await work(job);
    return here() ? { value } : null;
  } catch (error) {
    if (here()) {
      useGit.setState({ problem: problemOf(failed, error) });
      // Khung Git có thể đang không mở, mà im lặng thì người dùng tưởng đã xong.
      toastError(failed, error);
    }
    return null;
  } finally {
    if (here()) useGit.setState({ busy: null, job: null });
    historyMoved();
    void refresh();
  }
}

export function stop(): void {
  const { job } = useGit.getState();
  if (job) void call('git.stop', { job }).catch(() => {});
}

/** Commit những gì đang chọn. `false` khi không commit. */
export async function commit(): Promise<boolean> {
  const picked = pickedChanges();
  if (!picked.length || useGit.getState().busy) return false;
  const items = picked.flatMap(({ item }) => (item ? [item] : []));
  if (!(await saveFirst([], t('Commit chỉ lấy nội dung đã lưu trong file.'), items))) return false;
  const keys = picked.map(({ key }) => key);
  for (const check of contributions('commitChecks')) {
    if (!(await check.allows(keys))) return false;
  }
  const message = useGit.getState().message.trim() || suggestion(picked);
  const done = await during('commit', t('Chưa commit được'), () =>
    call('git.commit', { keys, message }),
  );
  if (!done) return false;
  useGit.setState({ message: '', toggled: [] });
  toast(t('Đã commit {count} mục', { count: done.value.items }), { kind: 'ok' });
  return true;
}

export async function pull(): Promise<boolean> {
  const done = await during('pull', t('Chưa lấy về được'), (job) => call('git.pull', { job }));
  if (!done) return false;
  const { commits, merged, conflicts } = done.value;
  if (conflicts) {
    openConflicts();
    toast(t('Còn {count} chỗ xung đột cần bạn chọn', { count: conflicts }), { kind: 'warn' });
    return false;
  }
  toast(commits ? t('Đã lấy về {count} commit', { count: commits }) : t('Không có gì mới'), {
    kind: 'ok',
    ...(merged
      ? { description: t('Đã tự ghép {count} mục hai bên cùng sửa', { count: merged }) }
      : {}),
  });
  return true;
}

export async function push(): Promise<boolean> {
  const done = await during('push', t('Chưa đẩy lên được'), (job) => call('git.push', { job }));
  if (!done) return false;
  toast(t('Đã đẩy nhánh {branch} lên {remote}', { ...done.value }), { kind: 'ok' });
  return true;
}

export async function fetchRemote(): Promise<boolean> {
  const done = await during('fetch', t('Chưa hỏi được remote'), (job) =>
    call('git.fetch', { job }),
  );
  return done !== null;
}

const hasRemote = (status: GitStatus | null) => Boolean(status?.remotes.length);

/** Commit, lấy về rồi đẩy lên. Dừng ở bước đầu tiên không xong và trả về `false`. */
export async function sync(): Promise<boolean> {
  if (pickedChanges().length && !(await commit())) return false;
  await refresh();
  const { status } = useGit.getState();
  if (status?.operation) return false;
  if (!hasRemote(status)) return true;
  if (status?.upstream && !(await pull())) return false;
  return push();
}

export async function discard(changes: FileChange[]): Promise<void> {
  if (!changes.length) return;
  const [first] = changes;
  const isAgreed = await confirm({
    title:
      changes.length === 1
        ? t('Bỏ thay đổi của “{name}”?', { name: first?.name ?? '' })
        : t('Bỏ thay đổi của {count} mục?', { count: changes.length }),
    message: t(
      'Nội dung trở về như ở commit gần nhất. Bản đang có còn lấy lại được từ thùng rác hoặc lịch sử thay đổi.',
    ),
    confirmLabel: t('Bỏ thay đổi'),
    danger: true,
  });
  if (!isAgreed) return;
  const done = await during('discard', t('Chưa bỏ được thay đổi'), () =>
    call('git.discard', { keys: changes.map(({ key }) => key) }),
  );
  if (done) toast(t('Đã bỏ thay đổi'), { kind: 'ok' });
}

export async function init(): Promise<void> {
  const done = await during('init', t('Chưa khởi tạo được'), () => call('git.init'));
  if (done) toast(t('Đã khởi tạo Git. Chưa có gì được commit'), { kind: 'ok' });
}

export function openDiff(key: string): void {
  openTab({ type: 'gitDiff', id: key }, { preview: true });
}

export function openConflicts(): void {
  openTab({ type: 'gitConflicts', id: 'gitConflicts' });
}

/** Đẩy nhánh lên rồi mở trang tạo pull request trong trình duyệt. */
export async function openRequestPage(): Promise<void> {
  await refresh();
  const { status } = useGit.getState();
  if (!status) return;
  const isPushed = status.upstream !== null && status.ahead === 0;
  if (!isPushed && !(await push())) return;
  try {
    const url = await call('git.requestPage');
    if (url) await platform.openExternal(url);
    else {
      toast(t('Chưa biết trang tạo pull request của máy chủ này'), {
        kind: 'warn',
        description: t('App hiểu GitHub, GitLab, Bitbucket và Azure DevOps.'),
      });
    }
  } catch (error) {
    toastError(t('Chưa mở được trình duyệt'), error);
  }
}
