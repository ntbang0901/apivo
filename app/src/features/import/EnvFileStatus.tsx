import { FileClock } from 'lucide-react';
import { t } from '@/i18n';
import { StatusButton } from '@/shell/StatusButton';
import { openDifferences } from './EnvFileDiff';
import { fileNameOf, useEnvFiles } from './envFiles';

/** Nằm lại ở thanh dưới sau khi lời báo ở góc đã tắt, cho tới khi người dùng cập nhật. */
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
