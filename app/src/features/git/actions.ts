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
 * Runs one git action, one at a time. On failure the message stays in the Git panel with the next step.
 * `null` on failure or when another action is running. `quiet` is an action done by itself: errors that will
 * go away do not pop up a notice while the user is busy with something else.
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
      // The Git panel may not be open, and silence makes the user think it is done.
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

/** Commits what is selected. Returns the number of items, `null` when nothing was committed. */
async function commitPicked(quiet = false): Promise<number | null> {
  const picked = pickedChanges();
  if (!picked.length || useGit.getState().busy) return null;
  const items = picked.flatMap(({ item }) => (item ? [item] : []));
  if (!(await saveFirst([], t('A commit only takes what is saved in the files.'), items)))
    return null;
  const keys = picked.map(({ key }) => key);
  for (const check of contributions('commitChecks')) {
    if (!(await check.allows(keys, quiet))) return null;
  }
  const message = useGit.getState().message.trim() || suggestion(picked);
  const done = await during(
    'commit',
    t('Could not commit'),
    () => call('git.commit', { keys, message }),
    quiet,
  );
  if (!done) return null;
  useGit.setState({ message: '' });
  return done.value.items;
}

export async function commit(): Promise<boolean> {
  const count = await commitPicked();
  if (count !== null) toast(t('Committed {count} {count:item|items}', { count }), { kind: 'ok' });
  return count !== null;
}

/** `null` while the pull is not finished, including with conflicts waiting for the user. */
async function pullNow(quiet = false): Promise<Pulled | null> {
  const done = await during('pull', t('Could not pull'), (job) => call('git.pull', { job }), quiet);
  if (!done) return null;
  const { conflicts } = done.value;
  if (!conflicts) return done.value;
  // An automatic pull must not yank the user from the tab they are working in.
  if (!quiet) openConflicts();
  toast(t('{count} {count:conflict|conflicts} need your choice', { count: conflicts }), {
    kind: 'warn',
    ...(quiet ? { action: { label: t('Show conflicts'), run: openConflicts } } : {}),
  });
  return null;
}

const mergedNote = ({ merged }: Pulled) =>
  merged
    ? t('Merged {count} {count:item|items} changed on both sides', { count: merged })
    : undefined;

export async function pull(): Promise<boolean> {
  const pulled = await pullNow();
  if (!pulled) return false;
  const { commits } = pulled;
  toast(
    commits
      ? t('Pulled {count} {count:commit|commits}', { count: commits })
      : t('Already up to date'),
    {
      kind: 'ok',
      description: mergedNote(pulled),
    },
  );
  return true;
}

const pushNow = (quiet = false) =>
  during('push', t('Could not push'), (job) => call('git.push', { job }), quiet);

export async function push(): Promise<boolean> {
  const done = await pushNow();
  if (!done) return false;
  toast(t('Pushed branch {branch} to {remote}', { ...done.value }), { kind: 'ok' });
  return true;
}

export async function fetchRemote(quiet = false): Promise<boolean> {
  const done = await during(
    'fetch',
    t('Could not fetch'),
    (job) => call('git.fetch', { job }),
    quiet,
  );
  return done !== null;
}

/**
 * Commit, pull, then push. Stops at the first step that fails and returns `false`. When done it reports
 * briefly in one message; `quiet` with no changes reports nothing.
 */
export async function sync(quiet = false): Promise<boolean> {
  const committed = pickedChanges().length ? await commitPicked(quiet) : 0;
  if (committed === null) return false;
  await refresh();
  const { status } = useGit.getState();
  if (!status || status.operation) return false;
  if (!status.remotes.length) {
    if (committed)
      toast(t('Committed {count} {count:item|items}', { count: committed }), { kind: 'ok' });
    return true;
  }
  const pulled = status.upstream ? await pullNow(quiet) : null;
  if (status.upstream && !pulled) return false;
  await refresh();
  const { ahead, upstream } = useGit.getState().status ?? status;
  const isPushing = committed > 0 || ahead > 0 || !upstream;
  if (isPushing && !(await pushNow(quiet))) return false;
  const told = [
    committed && t('committed {count} {count:item|items}', { count: committed }),
    pulled?.commits && t('pulled {count} {count:commit|commits}', { count: pulled.commits }),
    isPushing && t('pushed'),
  ].filter(Boolean);
  if (told.length) {
    const note = pulled ? mergedNote(pulled) : undefined;
    const description = [sentence(told.join(', ')), note].filter(Boolean).join('. ');
    toast(t('Synced'), { kind: 'ok', description });
  } else if (!quiet) toast(t('Already up to date'), { kind: 'ok' });
  return true;
}

export async function discard(changes: FileChange[]): Promise<void> {
  if (!changes.length) return;
  const [first] = changes;
  const isAgreed = await confirm({
    title:
      changes.length === 1
        ? t('Discard the changes to “{name}”?', { name: namedOr(first?.name) })
        : t('Discard the changes to {count} {count:item|items}?', { count: changes.length }),
    message: t(
      'The content returns to the last commit. You can still get the current version back from the trash or the change history.',
    ),
    confirmLabel: t('Discard changes'),
    danger: true,
  });
  if (!isAgreed) return;
  const done = await during('discard', t('Could not discard'), () =>
    call('git.discard', { keys: changes.map(({ key }) => key) }),
  );
  if (done) toast(t('Changes discarded'), { kind: 'ok' });
}

export async function init(): Promise<void> {
  const done = await during('init', t('Could not initialize'), () => call('git.init'));
  if (done) toast(t('Git is initialized. Nothing is committed yet'), { kind: 'ok' });
}

export function openDiff(key: string): void {
  openTab({ type: 'gitDiff', id: key }, { preview: true });
}

export function openConflicts(): void {
  openTab({ type: 'gitConflicts', id: 'gitConflicts' });
}

/** Pushes the branch and opens the pull request page in the browser. */
export async function openRequestPage(): Promise<void> {
  await refresh();
  const { status } = useGit.getState();
  if (!status) return;
  const isPushed = status.upstream !== null && status.ahead === 0;
  if (!isPushed && !(await push())) return;
  try {
    const page = await call('git.requestPage');
    if (!page) {
      toast(t('This remote has no web page to open a pull request on'), { kind: 'warn' });
      return;
    }
    await platform.openExternal(page.url);
    if (!page.isForm) {
      toast(t('Opened the repository page'), {
        description: t(
          'Create the pull request there. After your next push, the app opens the form directly.',
        ),
      });
    }
  } catch (error) {
    toastError(t("Couldn't open the browser"), error);
  }
}
