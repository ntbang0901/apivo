import { create } from 'zustand';
import type { FileChange, GitStatus } from '@/engine/api';
import { call, EngineError, errorMessage, whileHere } from '@/engine/client';
import { useFileStamp } from '@/features/parts/fileStamp';
import { t } from '@/i18n';
import { onEngine } from '@/state/events';
import { useSession } from '@/state/session';

export type Step =
  'init' | 'commit' | 'pull' | 'push' | 'fetch' | 'switch' | 'discard' | 'merge' | 'branch';

/** A git action just failed. `trouble` says which next-step button to offer. */
export interface Problem {
  /** `null` when reading the status failed. */
  step: Step | null;
  title: string;
  message: string;
  trouble: string | null;
}

interface GitState {
  /** `null` until the first read finishes. */
  status: GitStatus | null;
  problem: Problem | null;
  /** The running action, one at a time. */
  busy: Step | null;
  /** An open dialog already shows what went wrong, so a notice would say it twice. */
  isTold: boolean;
  /** The name for stopping the running action, for actions that call out. */
  job: string | null;
  /** Items where the user changed the default selection. */
  toggled: string[];
  message: string;
  /** Increments after each status read, so open tabs read their content again. */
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

/** Simply trying again works: offline, another git command running, or the user stopped it. */
export const isPassing = ({ trouble }: Problem): boolean => PASSING.includes(trouble ?? '');

/**
 * Files the app wrote are preselected. Other files in the folder are not, and neither are broken files:
 * sending one would break a colleague's machine too.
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
 * Reads the status again. A read already in flight may have started before the work that just finished, so it
 * does not count: wait for the one after it, and rapid calls all share that next one.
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
      // A status read error that clears stops being shown; an error from a user action stays.
      problem: problem?.step === null ? null : problem,
    }));
  } catch (error) {
    if (here()) useGit.setState({ problem: problemOf(t('Could not read Git'), error) });
  }
}

const SETTLE = 400;
let timer: ReturnType<typeof setTimeout> | undefined;

/** When several files change in a row, wait for things to settle before asking git. */
export function refreshSoon(): void {
  clearTimeout(timer);
  timer = setTimeout(() => void refresh(), SETTLE);
}

let started = false;

/**
 * Watches what makes the status stale: file changes, workspace switches, the user returning to the window.
 */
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
