import { X } from 'lucide-react';
import { t } from '@/i18n';
import { useTabs } from '@/state/tabs';
import { IconButton } from '@/ui/Button';
import styles from './Areas.module.css';
import { useSidePanel } from './areas';
import { contributions } from './registry';
import { Safe } from './Safe';
import { SidePanelIcons } from './SidePanelIcons';

export function SidePanelArea() {
  const [current, choose] = useSidePanel();
  const active = useTabs((state) => state.active);
  const panel = contributions('sidePanels').find(({ id }) => id === current);
  if (!panel || !active) return null;
  const View = panel.component;
  const opened = `${active.type}:${active.id}`;
  return (
    <aside className={styles.area} aria-label={panel.title()}>
      <SidePanelIcons inPanel />
      <header className={styles.heading}>
        <h2 className={styles.name}>{(panel.heading ?? panel.title)()}</h2>
        {panel.tools && <panel.tools key={opened} tab={active} />}
        <IconButton
          label={t('Close right panel')}
          icon={X}
          size="sm"
          onClick={() => choose(null)}
        />
      </header>
      <div className={styles.content}>
        <Safe place={`panel:${panel.id}`} of={opened}>
          <View key={opened} tab={active} />
        </Safe>
      </div>
    </aside>
  );
}
