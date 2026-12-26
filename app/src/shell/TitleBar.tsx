import {
  FolderOpen,
  PanelBottom,
  PanelLeft,
  PanelRight,
  Search,
  Settings,
  SquarePlus,
} from 'lucide-react';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { closeWorkspace, openWorkspace, useSession } from '@/state/session';
import { useTabs } from '@/state/tabs';
import { IconButton } from '@/ui/Button';
import { Kbd } from '@/ui/Kbd';
import { Menu } from '@/ui/Menu';
import { hasSidePanel, useDrawer, useSidebar, useSidePanel } from './areas';
import { contributions, runCommand } from './registry';
import { useShortcut } from './shortcuts';
import styles from './TitleBar.module.css';
import { pickAndOpen, startCreating } from './workspaces';

export function TitleBar() {
  const [sidebar] = useSidebar();
  const [drawer] = useDrawer();
  const [sidePanel] = useSidePanel();
  // Đổi tab là đổi những khung dùng được.
  useTabs((state) => state.active);
  return (
    <header
      className={styles.bar}
      data-tauri-drag-region
      data-traffic-lights={platform.hasTrafficLights || undefined}
    >
      <WorkspaceMenu />
      <SearchButton />
      <div className={styles.tools}>
        {contributions('title').map(({ id, component: Item }) => (
          <Item key={id} />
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

function WorkspaceMenu() {
  const { workspace, recent } = useSession();
  const others = recent.filter(({ id }) => id !== workspace?.id);
  return (
    <Menu
      items={() => [
        { heading: workspace?.name ?? '', detail: workspace?.path },
        others.length > 0 && '-',
        ...others.slice(0, 8).map(({ name, path }) => ({
          label: name,
          hint: path.split('/').at(-1),
          onSelect: () => void openWorkspace(path),
        })),
        others.length > 0 && '-',
        { label: t('Tạo workspace…'), icon: SquarePlus, onSelect: () => void startCreating() },
        { label: t('Mở thư mục…'), icon: FolderOpen, onSelect: () => void pickAndOpen() },
        '-',
        { label: t('Đóng workspace'), onSelect: () => void closeWorkspace() },
      ]}
    >
      <button type="button" className={styles.workspace}>
        <span className={styles.stamp} aria-hidden />
        <span className={styles.name}>{workspace?.name}</span>
      </button>
    </Menu>
  );
}

function SearchButton() {
  const shortcut = useShortcut('app.search');
  return (
    <button type="button" className={styles.search} onClick={() => runCommand('app.search')}>
      <Search size={13} aria-hidden />
      {t('Tìm request, lệnh, cài đặt')}
      {shortcut && <Kbd keys={shortcut} />}
    </button>
  );
}
