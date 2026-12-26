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
      title={t('Xem file khác gì với môi trường')}
      onClick={() => openDifferences(first.environment)}
    >
      {changed.length === 1
        ? t('File {file} đã đổi', { file: fileNameOf(first.path) })
        : t('{count} file .env đã đổi', { count: changed.length })}
    </StatusButton>
  );
}
