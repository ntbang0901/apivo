import type { FileChange, Pulled } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { historyMoved } from '@/features/parts/historyStamp';
import { saveFirst } from '@/features/parts/saveFirst';
import { sentence, t } from '@/i18n';
import { platform } from '@/platform';
import { contributions } from '@/shell/registry';
import { openTab } from '@/state/tabs';
import { confirm } from '@/ui/dialogs';
import { namedOr } from '@/ui/ItemName';
import { toast, toastError } from '@/ui/toast';
import { isPassing, pickedChanges, problemOf, refresh, type Step, useGit } from './state';
import { suggestion } from './suggestion';

/**
 * Chạy một việc git, mỗi lúc một việc. Hỏng thì lời báo nằm lại trong khung Git kèm cách làm tiếp.
 * `null` khi hỏng, hoặc khi đang có việc khác. `quiet` là việc máy tự làm: lỗi rồi sẽ tự hết thì
 * không bật thông báo lên giữa lúc người dùng đang làm việc khác.
 */
export async function during<T>(
  step: Step,
  failed: string,
  work: (job: string) => Promise<T>,
  quiet = false,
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
      const problem = problemOf(failed, error, step);
      useGit.setState({ problem });
      // Khung Git có thể đang không mở, mà im lặng thì người dùng tưởng đã xong.
      const isSilent =
        problem.trouble === 'Stopped' || useGit.getState().isTold || (quiet && isPassing(problem));
      if (!isSilent) toastError(failed, error);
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

/** Commit những gì đang chọn. Trả về số mục, `null` khi không commit. */
async function commitPicked(quiet = false): Promise<number | null> {
  const picked = pickedChanges();
  if (!picked.length || useGit.getState().busy) return null;
  const items = picked.flatMap(({ item }) => (item ? [item] : []));
  if (!(await saveFirst([], t('Commit chỉ lấy nội dung đã lưu trong file.'), items))) return null;
  const keys = picked.map(({ key }) => key);
  for (const check of contributions('commitChecks')) {
    if (!(await check.allows(keys, quiet))) return null;
  }
  const message = useGit.getState().message.trim() || suggestion(picked);
  const done = await during(
    'commit',
    t('Chưa commit được'),
    () => call('git.commit', { keys, message }),
    quiet,
  );
  if (!done) return null;
  useGit.setState({ message: '' });
  return done.value.items;
}

export async function commit(): Promise<boolean> {
  const count = await commitPicked();
  if (count !== null) toast(t('Đã commit {count} mục', { count }), { kind: 'ok' });
  return count !== null;
}

/** `null` khi chưa lấy về xong, kể cả khi còn xung đột chờ người dùng chọn. */
async function pullNow(quiet = false): Promise<Pulled | null> {
  const done = await during(
    'pull',
    t('Chưa lấy về được'),
    (job) => call('git.pull', { job }),
    quiet,
  );
  if (!done) return null;
  const { conflicts } = done.value;
  if (!conflicts) return done.value;
  // Máy tự lấy về thì đừng giật người dùng khỏi tab đang làm.
  if (!quiet) openConflicts();
  toast(t('Còn {count} chỗ xung đột cần bạn chọn', { count: conflicts }), {
    kind: 'warn',
    ...(quiet ? { action: { label: t('Xem xung đột'), run: openConflicts } } : {}),
  });
  return null;
}

const mergedNote = ({ merged }: Pulled) =>
  merged ? t('Đã tự ghép {count} mục hai bên cùng sửa', { count: merged }) : undefined;

export async function pull(): Promise<boolean> {
  const pulled = await pullNow();
  if (!pulled) return false;
  const { commits } = pulled;
  toast(commits ? t('Đã lấy về {count} commit', { count: commits }) : t('Không có gì mới'), {
    kind: 'ok',
    description: mergedNote(pulled),
  });
  return true;
}

const pushNow = (quiet = false) =>
  during('push', t('Chưa đẩy lên được'), (job) => call('git.push', { job }), quiet);

export async function push(): Promise<boolean> {
  const done = await pushNow();
  if (!done) return false;
  toast(t('Đã đẩy nhánh {branch} lên {remote}', { ...done.value }), { kind: 'ok' });
  return true;
}

export async function fetchRemote(quiet = false): Promise<boolean> {
  const done = await during(
    'fetch',
    t('Chưa hỏi được remote'),
    (job) => call('git.fetch', { job }),
    quiet,
  );
  return done !== null;
}

/**
 * Commit, lấy về rồi đẩy lên. Dừng ở bước đầu tiên không xong và trả về `false`. Xong thì kể gọn
 * trong một lời báo; `quiet` mà không có gì đổi thì khỏi báo.
 */
export async function sync(quiet = false): Promise<boolean> {
  const committed = pickedChanges().length ? await commitPicked(quiet) : 0;
  if (committed === null) return false;
  await refresh();
  const { status } = useGit.getState();
  if (!status || status.operation) return false;
  if (!status.remotes.length) {
    if (committed) toast(t('Đã commit {count} mục', { count: committed }), { kind: 'ok' });
    return true;
  }
  const pulled = status.upstream ? await pullNow(quiet) : null;
  if (status.upstream && !pulled) return false;
  await refresh();
  const { ahead, upstream } = useGit.getState().status ?? status;
  const isPushing = committed > 0 || ahead > 0 || !upstream;
  if (isPushing && !(await pushNow(quiet))) return false;
  const told = [
    committed && t('commit {count} mục', { count: committed }),
    pulled?.commits && t('lấy về {count} commit', { count: pulled.commits }),
    isPushing && t('đã đẩy lên'),
  ].filter(Boolean);
  if (told.length) {
    const note = pulled ? mergedNote(pulled) : undefined;
    const description = [sentence(told.join(', ')), note].filter(Boolean).join('. ');
    toast(t('Đã đồng bộ'), { kind: 'ok', description });
  } else if (!quiet) toast(t('Không có gì mới'), { kind: 'ok' });
  return true;
}

export async function discard(changes: FileChange[]): Promise<void> {
  if (!changes.length) return;
  const [first] = changes;
  const isAgreed = await confirm({
    title:
      changes.length === 1
        ? t('Bỏ thay đổi của “{name}”?', { name: namedOr(first?.name) })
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
    const page = await call('git.requestPage');
    if (!page) {
      toast(t('Remote này không có trang web để tạo pull request'), { kind: 'warn' });
      return;
    }
    await platform.openExternal(page.url);
    if (!page.isForm) {
      toast(t('Đã mở trang của repo'), {
        description: t('Hãy tạo pull request ở đó. Từ lần push sau, app sẽ mở thẳng trang tạo.'),
      });
    }
  } catch (error) {
    toastError(t('Chưa mở được trình duyệt'), error);
  }
}
