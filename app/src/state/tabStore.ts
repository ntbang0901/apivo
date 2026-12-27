import type {
  WorkspaceImperativeHandle,
  WorkspaceModel,
  WorkspaceNode,
} from 'react-resizable-panels';
import { normalizeWorkspaceModel } from 'react-resizable-panels';
import { create } from 'zustand';
import { isAlive } from './closedTabs';
import { recall, remember } from './memory';

/** Nội dung của một tab. `type` chọn thành phần vẽ nó, `id` là thứ được mở. */
export interface TabData {
  type: string;
  id: string;
  /** Mở tạm: tab này bị thay khi mở thứ khác mà chưa sửa gì. */
  preview?: boolean;
  /** Đứng đầu hàng, thu gọn, và không bị đóng cùng cả loạt. */
  pinned?: boolean;
}

export type TabsModel = WorkspaceModel<TabData>;
type Handle = WorkspaceImperativeHandle<TabData>;

export const EMPTY: TabsModel = { version: 1, root: { type: 'tabset', id: 'main', tabs: [] } };

export const useTabs = create<{
  model: TabsModel;
  /** Tab đang được làm việc. */
  active: TabData | null;
  /** Mọi tab, cái vừa xem đứng đầu. */
  recent: string[];
}>(() => ({ model: EMPTY, active: null, recent: [] }));

/** Khung tab đang vẽ trên trang. `null` khi chưa vẽ ra. */
export let handle: Handle | null = null;

export const tabKey = ({ type, id }: TabData): string => `${type}:${id}`;

let waiting: (() => void)[] = [];

export function attachTabs(next: Handle | null): void {
  handle = next;
  if (!next) return;
  followModel(next.getModel());
  for (const go of waiting) go();
  waiting = [];
}

/** Vừa mở workspace xong thì khung tab còn phải đợi trang vẽ ra. */
export const whenTabsReady = (): Promise<void> =>
  handle ? Promise.resolve() : new Promise((done) => waiting.push(done));

export function savedLayout(): TabsModel {
  const saved = normalizeWorkspaceModel<TabData>(recall('layout', EMPTY), {
    mapTab: (tab) => (isAlive(tab.data) ? tab : null),
  });
  return saved ?? EMPTY;
}

export function followModel(model: TabsModel): void {
  if (keepPinnedFirst(model)) return;
  const active = activeOf(model);
  const keys = allTabs(model).map(tabKey);
  useTabs.setState(({ recent }) => ({
    model,
    active,
    recent: [
      ...new Set([
        ...(active ? [tabKey(active)] : []),
        ...recent.filter((key) => keys.includes(key)),
        ...keys,
      ]),
    ],
  }));
  remember('layout', model);
}

/** Người dùng vừa chạm vào một khung khác, dù chưa đổi tab nào. */
export function followFocus(): void {
  if (handle && handle.getActiveTabsetId() !== undefined) {
    const active = activeOf(handle.getModel());
    if (active !== useTabs.getState().active) followModel(handle.getModel());
  }
}

/** Kéo thả đặt được tab thường lên trước tab ghim. Sửa lại rồi báo `true`, vì sẽ có lượt sau. */
function keepPinnedFirst(model: TabsModel): boolean {
  for (const { id, tabs } of tabsets(model.root)) {
    const index = tabs.findIndex((tab) => !tab.data.pinned);
    const late = index < 0 ? undefined : tabs.slice(index).find((tab) => tab.data.pinned);
    if (!late || !handle) continue;
    handle.moveTab(late.id, { tabsetId: id, index });
    return true;
  }
  return false;
}

function activeOf(model: TabsModel): TabData | null {
  const id = handle?.getActiveTabsetId();
  const sets = tabsets(model.root);
  const set = sets.find((set) => set.id === id) ?? sets[0];
  return set?.tabs.find((tab) => tab.id === set.selectedId)?.data ?? set?.tabs[0]?.data ?? null;
}

export type Tabset = Extract<WorkspaceNode<TabData>, { type: 'tabset' }>;

export function tabsets(node: WorkspaceNode<TabData>): Tabset[] {
  return node.type === 'tabset' ? [node] : node.children.flatMap(tabsets);
}

/** Khung tab nằm ở góc trên bên `side`, nơi đặt những nút của cả cửa sổ. */
export function cornerSet(model: TabsModel, side: 'left' | 'right'): string {
  if (model.maximizedTabsetId) return model.maximizedTabsetId;
  let node: WorkspaceNode<TabData> | undefined = model.root;
  while (node.type === 'split') {
    const first: boolean = node.orientation === 'vertical' || side === 'left';
    node = first ? node.children[0] : node.children.at(-1);
    if (!node) return '';
  }
  return node.id;
}

/** Số khung tab đứng cạnh nhau theo chiều ngang, để biết phần soạn cần rộng chừng nào. */
export function columnsOf(model: TabsModel): number {
  if (model.maximizedTabsetId) return 1;
  const across = (node: WorkspaceNode<TabData>): number => {
    if (node.type === 'tabset') return 1;
    const widths = node.children.map(across);
    return node.orientation === 'horizontal'
      ? widths.reduce((sum, width) => sum + width, 0)
      : Math.max(1, ...widths);
  };
  return across(model.root);
}

export function allTabs(model = useTabs.getState().model): TabData[] {
  return tabsets(model.root).flatMap((set) => set.tabs.map((tab) => tab.data));
}

/** Tab nằm ở khung đang bị che thì phải mở khung đó ra. */
export function selectTab(key: string): void {
  if (!handle) return;
  const { root, maximizedTabsetId } = handle.getModel();
  const set = tabsets(root).find(({ tabs }) => tabs.some(({ id }) => id === key));
  if (maximizedTabsetId && set?.id !== maximizedTabsetId) handle.restoreTabset();
  handle.selectTab(key);
}

export function currentSet(): Tabset | undefined {
  if (!handle) return undefined;
  const sets = tabsets(handle.getModel().root);
  const id = handle.getActiveTabsetId();
  return sets.find((set) => set.id === id) ?? sets[0];
}

export const tabsetOf = (tab: TabData): Tabset | undefined =>
  tabsets((handle?.getModel() ?? useTabs.getState().model).root).find(({ tabs }) =>
    tabs.some(({ id }) => id === tabKey(tab)),
  );

/** Tới một tab ở bất cứ khung nào, và làm việc tiếp ở khung đó. */
export function goToTab(key: string): void {
  selectTab(key);
  requestAnimationFrame(() => {
    document.querySelector<HTMLElement>(`[data-tab-id="${CSS.escape(key)}"]`)?.focus();
    followFocus();
  });
}
