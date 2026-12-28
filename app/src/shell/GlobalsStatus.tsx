import { t } from '@/i18n';
import { openItem, useTabs } from '@/state/tabs';
import { GLOBALS } from '@/state/tree';
import { StatusButton } from './StatusButton';

export function GlobalsStatus() {
  const isActive = useTabs(({ active }) => active?.type === 'item' && active.id === GLOBALS);
  return (
    <StatusButton
      title={t('Open global variables')}
      active={isActive}
      onClick={() => openItem(GLOBALS)}
    >
      {t('Globals')}
    </StatusButton>
  );
}
