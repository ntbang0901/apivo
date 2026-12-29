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

/** Every way of arranging the workspace, gathered into one button. */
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
        { heading: t('Response position') },
        place('rows', t('Below')),
        place('columns', t('Right')),
        place('auto', t('Depends on the width')),
        '-',
        command('view.maximizeRequest', t('Request only'), pane === 'request'),
        command('view.maximizeResponse', t('Response only'), pane === 'response'),
        '-',
        command('view.sidebar', t('Sidebar'), sidebar !== null),
        command('view.drawer', t('Bottom panel'), drawer !== null),
        command('view.sidePanel', t('Right panel'), sidePanel !== null),
        command('view.swapSides', t('Swap sidebars'), swapped),
        command('view.focus', t('Focus mode'), isFocusing),
        '-',
        { heading: t('Items on the bars') },
        { label: t('Main sections'), items: barMenu('rail') },
        { label: t('More information'), items: barMenu('panels') },
        { label: t('Status bar'), items: barMenu('status') },
        '-',
        command('view.reset', t('Reset layout')),
      ]}
    >
      <button type="button" className={styles.item} aria-label={t('Layout')}>
        <SlidersHorizontal size={14} strokeWidth={1.2} absoluteStrokeWidth aria-hidden />
      </button>
    </Menu>
  );
}
