import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { BusyLine } from '@/ui/Spinner';
import { stop } from './actions';
import { type Step, useGit } from './state';

const STEPS: Record<Step, () => string> = {
  init: () => t('Initializing…'),
  commit: () => t('Committing…'),
  pull: () => t('Pulling…'),
  push: () => t('Pushing…'),
  fetch: () => t('Fetching…'),
  switch: () => t('Switching branches…'),
  discard: () => t('Discarding…'),
  merge: () => t('Merging…'),
  branch: () => t('Updating branches…'),
};

/** Steps that may talk to a remote, so they can hang and the engine lets go of them. */
const STOPPABLE: Step[] = ['pull', 'push', 'fetch', 'branch'];

/** What git is doing right now, with a way out when it waits for a remote. */
export function StepLine({ className }: { className?: string | undefined }) {
  const { busy, job } = useGit();
  if (!busy) return null;
  return (
    <BusyLine
      size={13}
      className={className}
      actions={
        job &&
        STOPPABLE.includes(busy) && (
          <Button size="sm" variant="ghost" onClick={stop}>
            {t('Stop')}
          </Button>
        )
      }
    >
      {STEPS[busy]()}
    </BusyLine>
  );
}
