import { create } from 'zustand';
import { t } from '@/i18n';
import { type AppNews, platform, type UpdateProblem } from '@/platform';

type Stage = 'idle' | 'checking' | 'current' | 'found' | 'loading' | 'ready' | 'leaving';

export interface State {
  stage: Stage;
  news: AppNews | null;
  /** Percent downloaded. */
  percent: number;
  problem: UpdateProblem | null;
}

export const useUpdates = create<State>(() => ({
  stage: 'idle',
  news: null,
  percent: 0,
  problem: null,
}));

let watchers = 0;

/** An update panel is showing. Returns the function reporting it closed. */
export function beSeen(): () => void {
  watchers += 1;
  return () => {
    watchers -= 1;
  };
}

/** The user is looking at the update panel, so no corner reminder is needed. */
export const isSeen = (): boolean => watchers > 0;

/** Only the operating system window can replace itself. In a browser there is nothing about updates. */
export const canUpdate = (): boolean => platform.updates !== undefined;

const isProblem = (error: unknown): error is UpdateProblem =>
  typeof error === 'object' && error !== null && 'kind' in error && 'detail' in error;

const problemOf = (error: unknown): UpdateProblem =>
  isProblem(error) ? error : { kind: 'other', detail: String(error) };

/** A release host answering too fast makes "Checking" only flash, as if the press missed. */
const SEEN = 600;

export async function checkForUpdate(): Promise<void> {
  const { stage } = useUpdates.getState();
  if (!platform.updates || !['idle', 'current', 'found'].includes(stage)) return;
  useUpdates.setState({ stage: 'checking', problem: null });
  const seen = new Promise<void>((done) => setTimeout(done, SEEN));
  try {
    const news = await platform.updates.check();
    await seen;
    useUpdates.setState({ news, stage: news ? (news.ready ? 'ready' : 'found') : 'current' });
  } catch (error) {
    await seen;
    // If asking again fails, the version found earlier is still there.
    const back = useUpdates.getState().news ? 'found' : 'idle';
    useUpdates.setState({ stage: back, problem: problemOf(error) });
  }
}

export async function installUpdate(): Promise<void> {
  const { stage } = useUpdates.getState();
  if (!platform.updates || stage !== 'found') return;
  useUpdates.setState({ stage: 'loading', percent: 0, problem: null });
  try {
    await platform.updates.install((percent) =>
      useUpdates.setState((now) => ({ percent: Math.max(now.percent, percent) })),
    );
    useUpdates.setState({ stage: 'ready' });
  } catch (error) {
    useUpdates.setState({ stage: 'found', problem: problemOf(error) });
  }
}

/** The app waits for every window to finish writing before quitting, so the screen changes a bit later. */
export async function restartToUpdate(): Promise<void> {
  if (useUpdates.getState().stage !== 'ready') return;
  useUpdates.setState({ stage: 'leaving', problem: null });
  try {
    await platform.updates?.restart();
  } catch (error) {
    useUpdates.setState({ stage: 'ready', problem: problemOf(error) });
  }
}

export function reasonOf({ kind, detail }: UpdateProblem): string {
  switch (kind) {
    case 'offline':
      return t('Could not reach the release server. Check your connection and try again.');
    case 'untrusted':
      return t('The download is not signed by {app}, so it was discarded. Nothing was installed.');
    case 'unsupported':
      return t('This release has no package for your system.');
    case 'readOnly':
      return t(
        '{app} is running from where it was downloaded. Move it to Applications, open it again, then update.',
      );
    case 'denied':
      return t('You do not have permission to replace {app} where it is installed.');
    case 'busy':
      return t('Another window is already downloading this update.');
    case 'other':
      return detail ? t('Could not update: {detail}', { detail }) : t('Could not update.');
  }
}
