import { t } from '@/i18n';
import type { TabData } from '@/state/tabs';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { namedOr } from '@/ui/ItemName';
import { useRuns } from './runs';
import { stopRun } from './start';
import { isShowing } from './tab';

type Answer = 'stop' | 'keep';

/** Closing the tab of an unfinished run asks whether to stop it. */
export async function leaveRuns(tabs: TabData[]): Promise<boolean> {
  const runs = useRuns.getState().active.filter(({ id }) => tabs.some((tab) => isShowing(tab, id)));
  if (!runs.length) return true;
  const answer = await openDialog<Answer>((close) => (
    <StillRunning name={namedOr(runs[0]?.name)} count={runs.length} close={close} />
  ));
  if (!answer) return false;
  if (answer === 'stop') for (const { id } of runs) await stopRun(id);
  return true;
}

interface Props {
  name: string;
  count: number;
  close: (answer?: Answer) => void;
}

function StillRunning({ name, count, close }: Props) {
  return (
    <Dialog
      title={
        count === 1
          ? t('“{name}” is still running', { name })
          : t('{count} runs are still going', { count })
      }
      description={t(
        'Keep it going and the status bar shows progress, with a notice at the end. Stop it and what already ran stays under Runs.',
      )}
      submitLabel={t('Keep running')}
      extra={<Button onClick={() => close('stop')}>{t('Stop')}</Button>}
      onClose={() => close()}
      onSubmit={() => close('keep')}
    />
  );
}
