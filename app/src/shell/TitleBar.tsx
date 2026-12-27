import { House, PanelBottom, PanelLeft, PanelRight, Search, Settings } from 'lucide-react';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { useTabs } from '@/state/tabs';
import { IconButton } from '@/ui/Button';
import { Kbd } from '@/ui/Kbd';
import { hasSidePanel, useDrawer, useSidebar, useSidePanel } from './areas';
import { Opening } from './Opening';
import { contributions, runCommand } from './registry';
import { Safe } from './Safe';
import { useShortcut } from './shortcuts';
import styles from './TitleBar.module.css';
import { WorkspaceSwitcher } from './WorkspaceSwitcher';

export function TitleBar() {
  const [sidebar] = useSidebar();
  const [drawer] = useDrawer();
  const [sidePanel] = useSidePanel();
  // Theo cả tab chứ không chỉ loại của nó, vì đổi tab là đổi những khung dùng được.
  const atHome = useTabs((state) => state.active)?.type === 'home';
  return (
    <header
      className={styles.bar}
      data-tauri-drag-region="deep"
      data-traffic-lights={platform.hasTrafficLights || undefined}
    >
      <div className={styles.place}>
        <IconButton
          label={t('Trang chủ')}
          icon={House}
          active={atHome}
          shortcut={useShortcut('app.home')}
          onClick={() => runCommand('app.home')}
        />
        <WorkspaceSwitcher />
        <Opening />
      </div>
      <SearchButton />
      <div className={styles.tools}>
        {contributions('title').map(({ id, component: Item }) => (
          <Safe key={id} place={`title:${id}`} small>
            <Item />
          </Safe>
        ))}
        <IconButton
          label={t('Thanh bên')}
          icon={PanelLeft}
          active={sidebar !== null}
          shortcut={useShortcut('view.sidebar')}
          onClick={() => runCommand('view.sidebar')}
        />
        <IconButton
          label={t('Khung dưới')}
          icon={PanelBottom}
          active={drawer !== null}
          shortcut={useShortcut('view.drawer')}
          onClick={() => runCommand('view.drawer')}
        />
        <IconButton
          label={t('Khung phải')}
          icon={PanelRight}
          active={sidePanel !== null}
          disabled={!hasSidePanel()}
          shortcut={useShortcut('view.sidePanel')}
          onClick={() => runCommand('view.sidePanel')}
        />
        <IconButton
          label={t('Cài đặt')}
          icon={Settings}
          shortcut={useShortcut('app.settings')}
          onClick={() => runCommand('app.settings')}
        />
      </div>
    </header>
  );
}

function SearchButton() {
  const shortcut = useShortcut('app.search');
  return (
    <button
      type="button"
      className={styles.search}
      data-tour="palette"
      onClick={() => runCommand('app.search')}
    >
      <Search size={13} aria-hidden />
      {t('Tìm request, lệnh, cài đặt')}
      {shortcut && <Kbd keys={shortcut} />}
    </button>
  );
}
