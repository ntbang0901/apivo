import { shownVersion } from '@/brand/name';
import { t } from '@/i18n';
import { toast } from '@/ui/toast';
import { installUpdate, isSeen, reasonOf, restartToUpdate, useUpdates } from './state';

/**
 * Downloads and installs. If the user moved on, tell them when done; if they are watching, the panel says it.
 */
export async function update(): Promise<void> {
  await installUpdate();
  const { stage, news, problem } = useUpdates.getState();
  if (!news || isSeen()) return;
  if (stage === 'ready') {
    toast(t('{app} {version} is ready', { version: shownVersion(news.version) }), {
      kind: 'ok',
      action: { label: t('Restart now'), run: () => void restartToUpdate() },
    });
  } else if (problem) {
    toast(t('Could not update'), {
      kind: 'error',
      description: reasonOf(problem),
      action: { label: t('Try again'), run: () => void update() },
    });
  }
}
