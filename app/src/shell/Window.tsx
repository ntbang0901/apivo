import { type ReactNode, useCallback, useLayoutEffect, useRef } from 'react';
import { Group, Panel } from 'react-resizable-panels';
import { t } from '@/i18n';
import { useMemory } from '@/state/memory';
import { columnsOf, useTabs } from '@/state/tabs';
import { Divider } from '@/ui/Divider';
import {
  applyFit,
  type Side,
  showArea,
  useDrawer,
  useFolding,
  useSidebar,
  useSidePanel,
} from './areas';
import { DrawerArea } from './DrawerArea';
import { EditorArea } from './EditorArea';
import { FloatingSide } from './FloatingSide';
import { FocusBar } from './FocusBar';
import { FoldingPanel, keepSizes, nudgeSize, resetSize } from './FoldingPanel';
import { LostFolder } from './LostFolder';
import { useFocusMode, useLayoutVersion, useSwapped } from './layout';
import { Rail } from './Rail';
import { Sidebar } from './Sidebar';
import { SidePanelArea } from './SidePanelArea';
import { StatusBar } from './StatusBar';
import { LIMITS, SIZES, sizeOf } from './sizes';
import { TitleBar } from './TitleBar';
import styles from './Window.module.css';
import { fitWidths, ROOM } from './widths';

export function Window() {
  const isFocusing = useFocusMode();
  const swapped = useSwapped();
  const { version } = useLayoutVersion();
  return (
    <div className={styles.window}>
      {isFocusing ? (
        <FocusBar />
      ) : (
        <Region name="title">
          <TitleBar />
        </Region>
      )}
      <LostFolder />
      <div className={styles.body}>
        {isFocusing ? (
          <div className={styles.columns}>
            <EditorArea />
          </div>
        ) : (
          <Columns key={`${swapped} ${version}`} swapped={swapped} />
        )}
      </div>
      {!isFocusing && <StatusBar />}
    </div>
  );
}

/** One stop of the F6 key. */
function Region({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div data-region={name} className={styles.region}>
      {children}
    </div>
  );
}

function Columns({ swapped }: { swapped: boolean }) {
  const box = useRef<HTMLDivElement>(null);
  const [sidebar] = useSidebar();
  const [sidePanel] = useSidePanel();
  const { floating, drawn } = useFolding();
  const isOpen = { sidebar: sidebar !== null, sidePanel: sidePanel !== null };
  const room = useTabs(({ model }) => Math.max(ROOM, columnsOf(model) * NARROWEST_TABSET));
  const refit = useFit(box, isOpen.sidebar, room);

  const content: Record<Side, ReactNode> = {
    sidebar: (
      <div className={styles.side} data-tour="sidebar">
        <Rail />
        <Region name="sidebar">
          <Sidebar />
        </Region>
      </div>
    ),
    sidePanel: (
      <Region name="side-panel">
        <SidePanelArea />
      </Region>
    ),
  };
  const docked: Record<Side, boolean> = {
    sidebar: isOpen.sidebar && !floating.sidebar,
    sidePanel: isOpen.sidePanel && !floating.sidePanel,
  };
  const closeSidebar = useCallback(() => showArea('sidebar', null), []);
  const closePanel = useCallback(() => showArea('sidePanel', null), []);
  const sides = [
    [
      <FoldingPanel
        key="sidebar"
        id="sidebar"
        open={docked.sidebar}
        onClose={closeSidebar}
        {...LIMITS.sidebar}
        size={drawn.sidebar}
      >
        {content.sidebar}
      </FoldingPanel>,
      <Divider
        key="sidebar edge"
        label={t('Sidebar size')}
        hidden={!docked.sidebar}
        onReset={() => resetSize('sidebar')}
        onNudge={(by) => nudgeSize('sidebar', swapped ? -by : by)}
      />,
    ],
    [
      <Divider
        key="panel edge"
        label={t('Right panel size')}
        hidden={!docked.sidePanel}
        onReset={() => resetSize('side-panel')}
        onNudge={(by) => nudgeSize('side-panel', swapped ? by : -by)}
      />,
      <FoldingPanel
        key="side-panel"
        id="side-panel"
        open={docked.sidePanel}
        onClose={closePanel}
        {...LIMITS['side-panel']}
        size={drawn.sidePanel}
      >
        {content.sidePanel}
      </FoldingPanel>,
    ],
  ];
  // When sides swap the divider still has to sit between the panel and the editor.
  if (swapped) for (const side of sides.reverse()) side.reverse();
  const [before, after] = sides;
  return (
    <div ref={box} className={styles.columns}>
      <Group
        className={styles.group}
        onLayoutChanged={(layout, meta) => {
          keepSizes?.(layout, meta);
          if (meta.isUserInteraction) refit();
        }}
      >
        {before}
        <Panel id="center" minSize={room}>
          <Center />
        </Panel>
        {after}
      </Group>
      {(['sidebar', 'sidePanel'] as const).map(
        (side) =>
          floating[side] &&
          isOpen[side] && (
            <FloatingSide key={side} side={side} right={(side === 'sidebar') === swapped}>
              {content[side]}
            </FloatingSide>
          ),
      )}
    </div>
  );
}

function Center() {
  const [drawer] = useDrawer();
  return (
    <Group orientation="vertical" onLayoutChanged={keepSizes}>
      <Panel id="editor" minSize={220}>
        <EditorArea />
      </Panel>
      <Divider
        label={t('Bottom panel size')}
        hidden={drawer === null}
        onReset={() => resetSize('drawer')}
        onNudge={(by) => nudgeSize('drawer', -by)}
      />
      <FoldingPanel
        id="drawer"
        open={drawer !== null}
        onClose={useCallback(() => showArea('drawer', null), [])}
        min={110}
        max="75%"
      >
        <Region name="drawer">
          <DrawerArea />
        </Region>
      </FoldingPanel>
    </Group>
  );
}

/** Matches the tab row's `tabsetMinWidth`. */
const NARROWEST_TABSET = 280;

/**
 * Recomputes widths when the window resizes, when the sidebar opens or closes, and after the user finishes
 * dragging. Not while dragging the divider.
 */
function useFit(
  box: { current: HTMLElement | null },
  isSidebarOpen: boolean,
  room: number,
): () => void {
  const [sidebarSize] = useMemory('size sidebar', SIZES.sidebar, 'app');
  const [panelSize] = useMemory('size side-panel', SIZES['side-panel'], 'app');
  const [sidePanel] = useSidePanel();
  const isPanelOpen = sidePanel !== null;
  const check = useCallback(() => {
    const element = box.current;
    if (!element) return;
    const want = { sidebar: sizeOf('sidebar'), sidePanel: sizeOf('side-panel') };
    // A right panel put away for lack of room still counts as wanted open, so it does not pop up and hide
    // again.
    const isOpen = { sidebar: isSidebarOpen, sidePanel: isPanelOpen };
    applyFit(fitWidths(element.offsetWidth, want, isOpen, room));
  }, [box, isSidebarOpen, isPanelOpen, room]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: recompute when the user changes a chosen size
  useLayoutEffect(() => {
    const element = box.current;
    if (!element) return;
    check();
    const observer = new ResizeObserver(check);
    observer.observe(element);
    return () => observer.disconnect();
  }, [box, check, sidebarSize, panelSize]);
  return check;
}
