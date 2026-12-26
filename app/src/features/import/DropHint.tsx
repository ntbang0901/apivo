import { FolderInput } from 'lucide-react';
import { t } from '@/i18n';
import { DropHint as Hint } from '../parts/DropHint';

export function DropHint() {
  return (
    <Hint icon={FolderInput} title={t('Thả vào đây để nhập')}>
      {t('Bạn được xem trước, chưa có gì bị ghi.')}
    </Hint>
  );
}
