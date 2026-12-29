import { t } from '@/i18n';
import { useTabs } from '@/state/tabs';
import { ContextMenu } from '@/ui/Menu';
import { hasSidePanel, useSidebar, useSidePanel } from './areas';
import { barMenu, useBar } from './bars';
import { PanelToggle } from './PanelToggle';
import { contributions, runCommand } from './registry';
import { Safe } from './Safe';
import styles from './StatusBar.module.css';

export function StatusBar() {
  const items = useBar('status', contributions('status'));
  const [sidebar] = useSidebar();
  const [sidePanel] = useSidePanel();
  // Changing tabs changes which right panels are usable.
  useTabs((state) => state.active);
  const side = (wanted: 'left' | 'right') =>
    items
      .filter(({ side }) => side === wanted)
      .map(({ id, component: Item }) => (
        <div key={id} data-bar-item={id} className={styles.slot}>
          <Safe place={`status:${id}`} small>
            <Item />
          </Safe>
        </div>
      ));
  return (
    <ContextMenu items={(target) => barMenu('status', target)}>
      <footer className={styles.bar} data-region="status">
        <div className={styles.side}>
          <PanelToggle
            side="left"
            label={t('Sidebar')}
            command="view.sidebar"
            open={sidebar !== null}
            onClick={() => runCommand('view.sidebar')}
          />
          {side('left')}
        </div>
        <div className={styles.side}>
          {side('right')}
          <PanelToggle
            side="right"
            label={t('Right panel')}
            command="view.sidePanel"
            open={sidePanel !== null}
            disabled={!hasSidePanel()}
            onClick={() => runCommand('view.sidePanel')}
          />
        </div>
      </footer>
    </ContextMenu>
  );
}
