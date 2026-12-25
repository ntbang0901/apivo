import { Plus } from 'lucide-react';
import { useState } from 'react';
import {
  type TabNode,
  type TabRenderProps,
  Workspace,
  type WorkspaceProps,
} from 'react-resizable-panels';
import { t } from '@/i18n';
import { attachTabs, followModel, savedLayout, type TabData } from '@/state/tabs';
import { IconButton } from '@/ui/Button';
import { Divider } from '@/ui/Divider';
import { EmptyState } from '@/ui/Notice';
import { closeTabs } from './closing';
import styles from './EditorArea.module.css';
import { contributions } from './registry';
import { StartPage } from './StartPage';
import { NewMenu, TabHandle } from './TabHandle';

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
  void closeTabs(removedTabs.map((tab) => tab.data));
  return false;
};

const renderTab = (tab: TabNode<TabData>, props: TabRenderProps) => (
  <TabHandle tab={tab.data} handle={props} />
);

const renderTabContent = (tab: TabNode<TabData>) => {
  touch(tab.id);
  return <TabContent tab={tab.data} />;
};

const renderTabsetToolbar = () => (
  <NewMenu>
    <IconButton label={t('Mở tab mới')} icon={Plus} size="sm" />
  </NewMenu>
);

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
  return (
    <Workspace<TabData>
      className={styles.area}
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
      renderDragPreview={({ data }) => <Label tab={data} />}
      onBeforeModelChange={onBeforeModelChange}
      onModelChanged={onModelChanged}
    />
  );
}

const kindOf = ({ type }: TabData) => contributions('tabs').find((kind) => kind.type === type);

function TabContent({ tab }: { tab: TabData }) {
  const Content = kindOf(tab)?.component;
  return Content ? <Content tab={tab} /> : <EmptyState title={t('Không mở được loại tab này')} />;
}

function Label({ tab }: { tab: TabData }) {
  const Content = kindOf(tab)?.label;
  return Content && <Content tab={tab} />;
}
