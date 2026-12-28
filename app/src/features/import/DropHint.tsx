import { FolderInput } from 'lucide-react';
import { t } from '@/i18n';
import { DropHint as Hint } from '../parts/DropHint';

export function DropHint() {
  return (
    <Hint icon={FolderInput} title={t('Drop to import')}>
      {t('You get a preview first. Nothing is written yet.')}
    </Hint>
  );
}
