import { House, Search, Settings } from 'lucide-react';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { useTabs } from '@/state/tabs';
import { IconButton } from '@/ui/Button';
import { Kbd } from '@/ui/Kbd';
import { Opening } from './Opening';
import { contributions, runCommand, type TitleItem } from './registry';
import { Safe } from './Safe';
import { useShortcut } from './shortcuts';
import styles from './TitleBar.module.css';
import { WorkspaceSwitcher } from './WorkspaceSwitcher';

export function TitleBar() {
  const atHome = useTabs((state) => state.active)?.type === 'home';
  const items = contributions('title');
  return (
    <header
      className={styles.bar}
      data-tauri-drag-region="deep"
      data-traffic-lights={platform.hasTrafficLights || undefined}
    >
      <div className={styles.place}>
        <Items list={items.filter(({ side }) => side === 'left')} />
        <IconButton
          label={t('Trang chủ')}
          icon={House}
          size="sm"
          active={atHome}
          shortcut={useShortcut('app.home')}
          onClick={() => runCommand('app.home')}
        />
        <WorkspaceSwitcher />
        <Opening />
      </div>
      <SearchButton />
      <div className={styles.tools}>
        <Items list={items.filter(({ side }) => side === 'right')} />
        <IconButton
          label={t('Cài đặt')}
          icon={Settings}
          size="sm"
          shortcut={useShortcut('app.settings')}
          onClick={() => runCommand('app.settings')}
        />
      </div>
    </header>
  );
}

const Items = ({ list }: { list: TitleItem[] }) =>
  list.map(({ id, component: Item }) => (
    <Safe key={id} place={`title:${id}`} small>
      <Item />
    </Safe>
  ));

function SearchButton() {
  const shortcut = useShortcut('app.search');
  return (
    <button
      type="button"
      className={styles.search}
      data-tour="palette"
      aria-label={t('Tìm request, lệnh, cài đặt')}
      onClick={() => runCommand('app.search')}
    >
      <Search size={14} strokeWidth={1.2} absoluteStrokeWidth aria-hidden />
      {t('Tìm§thanh tiêu đề')}
      {shortcut && <Kbd keys={shortcut} />}
    </button>
  );
}
