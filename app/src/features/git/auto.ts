import { t } from '@/i18n';
import { docOf } from '@/state/docs';
import { hasUnsaved } from '@/state/drafts';
import { recall, remember } from '@/state/memory';
import { useSession } from '@/state/session';
import { isDialogOpen } from '@/ui/dialogs';
import { toast } from '@/ui/toast';
import { fetchRemote, sync } from './actions';
import { isPassing, pickedChanges, useGit } from './state';

/** This workspace's automation choices, everything off until turned on. */
export interface Auto {
  fetch: boolean;
  sync: boolean;
  /** Minutes between runs. */
  every: number;
}

export const AUTO_KEY = 'git auto';
export const NO_AUTO: Auto = { fetch: false, sync: false, every: 10 };
export const EVERY = [5, 10, 30, 60];

const TICK = 30_000;

let last = Date.now();
let started = false;

export function startAuto(): void {
  if (started) return;
  started = true;
  setInterval(() => void run(Date.now()), TICK);
  useSession.subscribe(({ workspace }, before) => {
    // Right after opening a workspace it waits a full period and does nothing at once.
    if (workspace?.id !== before.workspace?.id) last = Date.now();
  });
}

export async function run(now: number): Promise<void> {
  const auto = recall<Auto>(AUTO_KEY, NO_AUTO);
  if (!(auto.fetch || auto.sync) || now - last < auto.every * 60_000) return;
  const { status, busy } = useGit.getState();
  if (useSession.getState().phase !== 'open' || busy || isDialogOpen()) return;
  if (status?.state !== 'ready' || !status.remotes.length || status.operation) return;
  // While something to commit is half edited it waits: popping up a save prompt out of nowhere is a nuisance.
  if (auto.sync && pickedChanges().some(({ item }) => item && hasUnsaved(docOf(item)))) return;
  last = now;
  if (await (auto.sync ? sync(true) : fetchRemote(true))) return;
  // Offline or another git command holding the repository: try next time. Anything else stops for good, so it
  // does not retry forever. Ask about this run's own result, since the state read afterwards may not have
  // arrived.
  const { problem } = useGit.getState();
  if (problem && isPassing(problem)) return;
  const off = auto.sync ? { sync: false } : { fetch: false };
  remember(AUTO_KEY, { ...recall<Auto>(AUTO_KEY, NO_AUTO), ...off });
  toast(auto.sync ? t('Auto sync was turned off') : t('Auto fetch was turned off'), {
    kind: 'warn',
    description: t('The last run did not finish. See the Git panel, fix it, then turn it back on.'),
    timeout: 15_000,
  });
}
