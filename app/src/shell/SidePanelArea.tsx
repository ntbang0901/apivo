import { X } from 'lucide-react';
import { t } from '@/i18n';
import { type TabData, useTabs } from '@/state/tabs';
import { IconButton } from '@/ui/Button';
import styles from './Areas.module.css';
import { useSidePanel } from './areas';
import { contributions, type SidePanel } from './registry';
import { Safe } from './Safe';
import { SidePanelIcons } from './SidePanelIcons';

export function SidePanelArea() {
  const [current, choose] = useSidePanel();
  const active = useTabs((state) => state.active);
  const panel = contributions('sidePanels').find(({ id }) => id === current);
  if (!panel || !(active || panel.anywhere)) return null;
  return (
    <aside className={styles.area} aria-label={panel.title()}>
      <SidePanelIcons inPanel />
      <Body panel={panel} tab={active} close={() => choose(null)} />
    </aside>
  );
}

interface Props {
  panel: SidePanel;
  tab: TabData | null;
  close: () => void;
}

function Body({ panel, tab, close }: Props) {
  // What a section of one tab holds is dropped with the tab; a section for anywhere keeps it.
  const opened = panel.anywhere ? panel.id : `${tab?.type}:${tab?.id}`;
  const parts = () => {
    if (panel.anywhere) {
      return {
        tools: panel.tools && <panel.tools key={opened} tab={tab} />,
        view: <panel.component key={opened} tab={tab} />,
      };
    }
    if (!tab) return { tools: null, view: null };
    return {
      tools: panel.tools && <panel.tools key={opened} tab={tab} />,
      view: <panel.component key={opened} tab={tab} />,
    };
  };
  const { tools, view } = parts();
  return (
    <>
      <header className={styles.heading}>
        <h2 className={styles.name}>{(panel.heading ?? panel.title)()}</h2>
        {tools}
        <IconButton label={t('Close right panel')} icon={X} size="sm" onClick={close} />
      </header>
      <div className={styles.content}>
        <Safe place={`panel:${panel.id}`} of={opened}>
          {view}
        </Safe>
      </div>
    </>
  );
}
