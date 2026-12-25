import { type ReactNode, useCallback, useLayoutEffect, useRef } from 'react';
import { Group, Panel } from 'react-resizable-panels';
import { t } from '@/i18n';
import { useTabs } from '@/state/tabs';
import { Divider } from '@/ui/Divider';
import {
  applyFloating,
  chooseFloating,
  ROOM,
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
import { FoldingPanel, resetSize } from './FoldingPanel';
import { useFocusMode, useLayoutVersion, useSwapped } from './layout';
import { Rail } from './Rail';
import { contributions } from './registry';
import { Sidebar } from './Sidebar';
import { SidePanelArea, SidePanelRail } from './SidePanelArea';
import { StatusBar } from './StatusBar';
import { sizeOf } from './sizes';
import { TitleBar } from './TitleBar';
import styles from './Window.module.css';

export function Window() {
  const isFocusing = useFocusMode();
  const swapped = useSwapped();
  const { version } = useLayoutVersion();
  const rails = [<Rail key="rail" />, <SidePanelRail key="panels" />];
  if (swapped) rails.reverse();
  const [left, right] = rails;
  return (
    <div className={styles.window}>
      {isFocusing ? <FocusBar /> : <Region name="title">{<TitleBar />}</Region>}
      <div className={styles.body} data-bare={isFocusing || undefined}>
        {!isFocusing && left}
        {isFocusing ? (
          <div className={styles.columns}>
            <EditorArea />
          </div>
        ) : (
          <Columns key={`${swapped} ${version}`} swapped={swapped} />
        )}
        {!isFocusing && right}
      </div>
      {!isFocusing && <StatusBar />}
    </div>
  );
}

/** Một chặng của phím F6. */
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
  const { floating } = useFolding();
  const active = useTabs((state) => state.active);
  const panel = contributions('sidePanels').find(({ id }) => id === sidePanel);
  const isOpen = { sidebar: sidebar !== null, sidePanel: Boolean(panel?.accepts(active)) };
  useFloatingByWidth(box, isOpen.sidebar);

  const content: Record<Side, ReactNode> = {
    sidebar: (
      <Region name="sidebar">
        <Sidebar />
      </Region>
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
        min={190}
        max={620}
      >
        {content.sidebar}
      </FoldingPanel>,
      <Divider
        key="sidebar edge"
        label={t('Cỡ của thanh bên')}
        hidden={!docked.sidebar}
        onReset={() => resetSize('sidebar')}
      />,
    ],
    [
      <Divider
        key="panel edge"
        label={t('Cỡ của khung phải')}
        hidden={!docked.sidePanel}
        onReset={() => resetSize('side-panel')}
      />,
      <FoldingPanel
        key="side-panel"
        id="side-panel"
        open={docked.sidePanel}
        onClose={closePanel}
        min={240}
        max={760}
      >
        {content.sidePanel}
      </FoldingPanel>,
    ],
  ];
  // Đổi chỗ thì nét kẻ vẫn phải nằm giữa khung và phần soạn thảo.
  if (swapped) for (const side of sides.reverse()) side.reverse();
  const [before, after] = sides;
  return (
    <div ref={box} className={styles.columns}>
      <Group className={styles.group}>
        {before}
        <Panel id="center" minSize={ROOM - 120}>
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
    <Group orientation="vertical">
      <Panel id="editor" minSize={160}>
        <EditorArea />
      </Panel>
      <Divider
        label={t('Cỡ của khung dưới')}
        hidden={drawer === null}
        onReset={() => resetSize('drawer')}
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

/** Chỉ xét lại khi cửa sổ đổi cỡ hoặc khi mở đóng thanh bên, không xét giữa lúc đang kéo nét kẻ. */
function useFloatingByWidth(box: { current: HTMLElement | null }, isSidebarOpen: boolean): void {
  useLayoutEffect(() => {
    const element = box.current;
    if (!element) return;
    const check = () => {
      const sizes = { sidebar: sizeOf('sidebar'), sidePanel: sizeOf('side-panel') };
      applyFloating(chooseFloating(element.offsetWidth, sizes, isSidebarOpen));
    };
    check();
    const observer = new ResizeObserver(check);
    observer.observe(element);
    return () => observer.disconnect();
  }, [box, isSidebarOpen]);
}
