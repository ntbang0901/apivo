import { Cookie } from 'lucide-react';
import { t } from '@/i18n';
import { StatusButton } from '@/shell/StatusButton';
import { useShortcut } from '@/shell/shortcuts';
import { useSettings } from '@/state/settings';
import { useTabs } from '@/state/tabs';
import { openCookies } from '../parts/cookies';

export function CookieStatus() {
  const isUsed = useSettings(({ send }) => send.useCookies ?? true);
  const isOpen = useTabs(({ active }) => active?.type === 'cookies');
  return (
    <StatusButton
      icon={Cookie}
      title={isUsed ? t('Mở kho cookie') : t('Kho cookie đang tắt. Bấm để mở.')}
      shortcut={useShortcut('cookies.open')}
      active={isOpen}
      onClick={() => openCookies()}
    >
      {isUsed ? t('Cookie') : t('Cookie: tắt')}
    </StatusButton>
  );
}
