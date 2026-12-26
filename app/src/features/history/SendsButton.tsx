import { History, Pin, PinOff } from 'lucide-react';
import type { SendReport } from '@/engine/api';
import { t } from '@/i18n';
import { showArea, useSidePanel } from '@/shell/areas';
import { useShortcut } from '@/shell/shortcuts';
import { recall } from '@/state/memory';
import { IconButton } from '@/ui/Button';
import type { MenuEntry } from '@/ui/Menu';
import { entriesOf, keepSends } from './actions';
import { viewingOf } from './viewing';

export const PANEL = 'sends';

export function togglePanel(): void {
  const isOpen = recall<string | null>('sidePanel', null) === PANEL;
  showArea('sidePanel', isOpen ? null : PANEL);
}

export function SendsButton() {
  const [panel] = useSidePanel();
  return (
    <IconButton
      label={t('Các lần gửi của request này')}
      icon={History}
      size="sm"
      active={panel === PANEL}
      shortcut={useShortcut('history.sends')}
      onClick={togglePanel}
    />
  );
}

export function responseEntries(id: string, { history }: SendReport): MenuEntry[] {
  if (history === null) return [];
  const [entry = viewingOf(id)?.opened.request.entry] = entriesOf([history]);
  const isKept = entry?.kept ?? false;
  return [
    {
      label: isKept ? t('Bỏ ghim lần gửi này') : t('Ghim lần gửi này trong lịch sử'),
      icon: isKept ? PinOff : Pin,
      onSelect: () => void keepSends([history], !isKept),
    },
    {
      label: t('Xem các lần gửi của request này'),
      icon: History,
      onSelect: () => showArea('sidePanel', PANEL),
    },
  ];
}
