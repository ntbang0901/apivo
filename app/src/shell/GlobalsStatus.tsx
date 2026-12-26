import { Globe } from 'lucide-react';
import { t } from '@/i18n';
import { openItem, useTabs } from '@/state/tabs';
import { GLOBALS } from '@/state/tree';
import { StatusButton } from './StatusButton';

export function GlobalsStatus() {
  const isActive = useTabs(({ active }) => active?.type === 'item' && active.id === GLOBALS);
  return (
    <StatusButton
      icon={Globe}
      title={t('Mở biến toàn cục')}
      active={isActive}
      onClick={() => openItem(GLOBALS)}
    >
      {t('Biến toàn cục')}
    </StatusButton>
  );
}
