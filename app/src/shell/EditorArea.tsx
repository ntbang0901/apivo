import clsx from 'clsx';
import { ChevronDown, Minimize2 } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import {
  type TabNode,
  type TabRenderProps,
  Workspace,
  type WorkspaceProps,
} from 'react-resizable-panels';
import { t } from '@/i18n';
import { togglePaneSize } from '@/state/panes';
import { useSettings } from '@/state/settings';
import {
  attachTabs,
  cornerSet,
  followModel,
  savedLayout,
  type TabData,
  useTabs,
} from '@/state/tabs';
import { Button, IconButton } from '@/ui/Button';
import { Divider } from '@/ui/Divider';
import { EmptyState } from '@/ui/Notice';
import { useSidePanel } from './areas';
import { closeTabs } from './closing';
import styles from './EditorArea.module.css';
import { keepScroll } from './keepScroll';
import { useFocusMode, useSwapped } from './layout';
import { NewMenu } from './NewMenu';
import { contributions } from './registry';
import { Safe } from './Safe';
import { SidePanelIcons } from './SidePanelIcons';
import { StartPage } from './StartPage';
import { useShortcut } from './shortcuts';
import { NewTabButton, TabHandle } from './TabHandle';
import { TabLabel } from './TabLabel';
import { openTabSearch } from './TabSearch';
import { describeMove, TabStripCare } from './TabStrip';
import { TabSwitcher } from './TabSwitcher';
import { kindOf } from './tabNames';
import { useUnsavedCount } from './unsavedTabs';

type Props = WorkspaceProps<TabData>;

/** Tab lâu không xem thì gỡ ra khỏi trang; khung soạn tự nhớ chỗ đang đọc. */
const KEPT_ALIVE = 12;
const recent: string[] = [];

function touch(id: string | undefined): void {
  if (!id || recent.at(-1) === id) return;
  const known = recent.indexOf(id);
  if (known >= 0) recent.splice(known, 1);
  recent.push(id);
  if (recent.length > KEPT_ALIVE) recent.shift();
}

const keepAlive = ({ id }: TabNode<TabData>) =>
  recent.includes(id) ? ('keep-mounted' as const) : ('unmount' as const);

const onModelChanged: Props['onModelChanged'] = (model) => {
  followModel(model);
};

/** Mọi cách đóng tab đều phải qua cùng một chỗ, nơi hỏi người dùng có lưu không. */
const onBeforeModelChange: Props['onBeforeModelChange'] = ({ reason, removedTabs }) => {
  if (reason !== 'close') return true;
  // Đóng bằng phím Delete thì phím vẫn đứng ở hàng tab, để đóng tiếp hay đi sang tab khác.
  const header = document.activeElement?.closest('[data-tab]')?.closest('[data-tabset-header]');
  void closeTabs(removedTabs.map((tab) => tab.data)).then((isClosed) => {
    if (!isClosed || !header) return;
    requestAnimationFrame(() => {
      header.querySelector<HTMLElement>('[data-tab-selected]')?.focus();
    });
  });
  return false;
};

const renderTab = (tab: TabNode<TabData>, props: TabRenderProps) => (
  <TabHandle tab={tab.data} handle={props} />
);

const renderTabContent = (tab: TabNode<TabData>) => {
  touch(tab.id);
  return <TabContent tab={tab.data} />;
};

const renderTabsetToolbar: Props['renderTabsetToolbar'] = ({ id }) => <Toolbar tabset={id} />;

function Toolbar({ tabset }: { tabset: string }) {
  const search = useShortcut('tab.search');
  const unsaved = useUnsavedCount();
  const isCovering = useTabs(({ model }) => model.maximizedTabsetId === tabset);
  return (
    <>
      <NewTabButton />
      {isCovering && (
        <Button size="sm" variant="ghost" icon={Minimize2} onClick={togglePaneSize}>
          {t('Show the other panes')}
        </Button>
      )}
      <span className={styles.all}>
        <IconButton
          label={t('Search tabs')}
          icon={ChevronDown}
          size="sm"
          shortcut={search}
          data-tab-search
          onClick={() => void openTabSearch()}
        />
        {unsaved > 0 && (
          <span
            className={styles.unsaved}
            title={t('{count} unsaved {count:tab|tabs}', { count: unsaved })}
          >
            {unsaved}
          </span>
        )}
      </span>
      <Corner tabset={tabset} />
    </>
  );
}

/**
 * Những thứ của cả cửa sổ nằm cuối hàng tab của khung trên cùng bên phải. Đổi chỗ hai bên thì các biểu
 * tượng của khung bên đứng đầu hàng tab của khung bên trái.
 */
function Corner({ tabset }: { tabset: string }) {
  const model = useTabs((state) => state.model);
  const swapped = useSwapped();
  const isFocusing = useFocusMode();
  const [panel] = useSidePanel();
  const hasIcons =
    !isFocusing && panel === null && cornerSet(model, swapped ? 'left' : 'right') === tabset;
  const isRight = cornerSet(model, 'right') === tabset;
  return (
    <>
      {isRight &&
        contributions('tabTools').map(({ id, component: Item }) => (
          <Safe key={id} place={`tabTool:${id}`} small>
            <Item />
          </Safe>
        ))}
      {hasIcons && (
        <span className={swapped ? styles.lead : undefined}>
          <SidePanelIcons />
        </span>
      )}
    </>
  );
}

const CLASSES: Props['classNames'] = {
  tabset: styles.tabset,
  header: styles.header,
  tabList: styles.list,
  tab: styles.tab,
  toolbar: styles.toolbar,
  tabPanels: styles.panels,
  tabContent: styles.content,
  dropIndicator: styles.indicator,
  dragPreview: styles.preview,
};

export function EditorArea() {
  const [initial] = useState(savedLayout);
  const area = useRef<HTMLDivElement>(null);
  const wraps = useSettings(({ wrapTabs }) => wrapTabs);
  useEffect(() => (area.current ? keepScroll(area.current) : undefined), []);
  return (
    <>
      <Workspace<TabData>
        className={clsx(styles.area, wraps && styles.wrap)}
        elementRef={area}
        getKeyboardMoveAnnouncement={describeMove}
        classNames={CLASSES}
        defaultModel={initial}
        workspaceRef={attachTabs}
        lazyTabContent
        hiddenTabBehavior={keepAlive}
        tabRemovalSelectionBehavior="recent"
        tabsetMinWidth="280px"
        tabsetMinHeight="120px"
        renderTab={renderTab}
        renderTabContent={renderTabContent}
        renderTabsetToolbar={renderTabsetToolbar}
        renderEmptyTabset={() => <StartPage />}
        renderSeparator={() => <Divider />}
        renderDragPreview={({ data }) => <TabLabel tab={data} />}
        onBeforeModelChange={onBeforeModelChange}
        onModelChanged={onModelChanged}
      />
      <TabStripCare area={area} />
      <TabSwitcher />
      <NewMenu />
    </>
  );
}

function TabContent({ tab }: { tab: TabData }) {
  const Content = kindOf(tab)?.component;
  if (!Content) return <EmptyState title={t("This kind of tab can't be opened")} />;
  return (
    <Safe place={`tab:${tab.type}`} of={tab.id}>
      <Content tab={tab} />
    </Safe>
  );
}
