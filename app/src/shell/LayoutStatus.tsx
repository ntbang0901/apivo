import { SlidersHorizontal } from 'lucide-react';
import type { RequestLayout } from '@/engine/api';
import { t } from '@/i18n';
import { changeSettings, useSettings } from '@/state/settings';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { useDrawer, useSidebar, useSidePanel } from './areas';
import { barMenu } from './bars';
import { useFocusMode, usePane, useSwapped } from './layout';
import { findCommand, isUsable, runCommand } from './registry';
import styles from './StatusBar.module.css';
import { shortcutOf } from './shortcuts';

/** Mọi cách sắp chỗ làm việc, gom vào một nút. */
export function LayoutStatus() {
  const [sidebar] = useSidebar();
  const [drawer] = useDrawer();
  const [sidePanel] = useSidePanel();
  const layout = useSettings(({ requestLayout }) => requestLayout);
  const pane = usePane();
  const swapped = useSwapped();
  const isFocusing = useFocusMode();
  const command = (id: string, label: string, checked?: boolean): MenuEntry => {
    const found = findCommand(id);
    return (
      found && {
        label,
        shortcut: shortcutOf(found),
        disabled: !isUsable(found),
        ...(checked === undefined ? {} : { checked }),
        onSelect: () => runCommand(id),
      }
    );
  };
  const place = (value: RequestLayout, label: string): MenuEntry => ({
    label,
    checked: layout === value,
    onSelect: () => changeSettings({ requestLayout: value }),
  });
  return (
    <Menu
      side="top"
      align="end"
      items={() => [
        { heading: t('Chỗ của response') },
        place('rows', t('Bên dưới')),
        place('columns', t('Bên phải')),
        place('auto', t('Tùy bề ngang còn lại')),
        '-',
        command('view.maximizeRequest', t('Chỉ phần soạn request'), pane === 'request'),
        command('view.maximizeResponse', t('Chỉ response'), pane === 'response'),
        '-',
        command('view.sidebar', t('Thanh bên'), sidebar !== null),
        command('view.drawer', t('Khung dưới'), drawer !== null),
        command('view.sidePanel', t('Khung phải'), sidePanel !== null),
        command('view.swapSides', t('Đổi chỗ hai thanh bên'), swapped),
        command('view.focus', t('Chế độ tập trung'), isFocusing),
        '-',
        { heading: t('Mục trên các thanh') },
        { label: t('Các mục chính'), items: barMenu('rail') },
        { label: t('Thông tin thêm'), items: barMenu('panels') },
        { label: t('Thanh dưới'), items: barMenu('status') },
        '-',
        command('view.reset', t('Đặt lại bố cục')),
      ]}
    >
      <button type="button" className={styles.item} aria-label={t('Bố cục')}>
        <SlidersHorizontal size={14} strokeWidth={1.2} absoluteStrokeWidth aria-hidden />
      </button>
    </Menu>
  );
}
