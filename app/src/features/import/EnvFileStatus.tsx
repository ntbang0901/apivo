import { FileClock } from 'lucide-react';
import { t } from '@/i18n';
import { StatusButton } from '@/shell/StatusButton';
import { openDifferences } from './EnvFileDiff';
import { fileNameOf, useEnvFiles } from './envFiles';

/** Stays in the status bar after the corner notice is gone, until the user updates. */
export function EnvFileStatus() {
  const files = useEnvFiles((state) => state.files);
  const changed = files.filter(({ state }) => state === 'changed');
  const [first] = changed;
  if (!first) return null;
  return (
    <StatusButton
      icon={FileClock}
      title={t('See how the file differs from the environment')}
      onClick={() => openDifferences(first.environment)}
    >
      {changed.length === 1
        ? t('{file} has changed', { file: fileNameOf(first.path) })
        : t('{count} .env files have changed', { count: changed.length })}
    </StatusButton>
  );
}
