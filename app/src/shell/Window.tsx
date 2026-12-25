import { useCallback } from 'react';
import { Group, Panel } from 'react-resizable-panels';
import { useTabs } from '@/state/tabs';
import { Divider } from '@/ui/Divider';
import { showArea, useDrawer, useSidebar, useSidePanel } from './areas';
import { DrawerArea } from './DrawerArea';
import { EditorArea } from './EditorArea';
import { FoldingPanel } from './FoldingPanel';
import { LostFolder } from './LostFolder';
import { Rail } from './Rail';
import { contributions } from './registry';
import { Sidebar } from './Sidebar';
import { SidePanelArea, SidePanelRail } from './SidePanelArea';
import { StatusBar } from './StatusBar';
import { TitleBar } from './TitleBar';
import styles from './Window.module.css';

export function Window() {
  const [sidebar] = useSidebar();
  const [drawer] = useDrawer();
  const [sidePanel] = useSidePanel();
  const active = useTabs((state) => state.active);
  const panel = contributions('sidePanels').find(({ id }) => id === sidePanel);
  const showPanel = Boolean(panel?.accepts(active));
  return (
    <div className={styles.window}>
      <TitleBar />
      <LostFolder />
      <div className={styles.body}>
        <Rail />
        <Group className={styles.columns}>
          <FoldingPanel
            id="sidebar"
            open={sidebar !== null}
            onClose={useCallback(() => showArea('sidebar', null), [])}
            size={270}
            min={190}
            max={620}
          >
            <Sidebar />
          </FoldingPanel>
          <Divider hidden={sidebar === null} />
          <Panel id="center" minSize={320}>
            <Group orientation="vertical">
              <Panel id="editor" minSize={160}>
                <EditorArea />
              </Panel>
              <Divider hidden={drawer === null} />
              <FoldingPanel
                id="drawer"
                open={drawer !== null}
                onClose={useCallback(() => showArea('drawer', null), [])}
                size={240}
                min={110}
                max="75%"
              >
                <DrawerArea />
              </FoldingPanel>
            </Group>
          </Panel>
          <Divider hidden={!showPanel} />
          <FoldingPanel
            id="side-panel"
            open={showPanel}
            onClose={useCallback(() => showArea('sidePanel', null), [])}
            size={340}
            min={240}
            max={760}
          >
            <SidePanelArea />
          </FoldingPanel>
        </Group>
        <SidePanelRail />
      </div>
      <StatusBar />
    </div>
  );
}
