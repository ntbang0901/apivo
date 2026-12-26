import { act, render } from '@testing-library/react';
import { Workspace } from 'react-resizable-panels';
import { beforeEach, describe, expect, it } from 'vitest';
import { fakeEngine } from '../../tests/engine';
import { fillWorld } from '../../tests/world';
import { blankRequest } from './blank';
import { useClosedTabs } from './closedTabs';
import { fillMemory } from './memory';
import { joinPanes, restoreModel, splitTab, togglePaneSize } from './panes';
import {
  allTabs,
  attachTabs,
  EMPTY,
  followModel,
  goToTab,
  openTab,
  removeTab,
  type TabData,
  tabKey,
  useTabs,
} from './tabs';
import { stepVisit } from './visits';

const item = (id: string): TabData => ({ type: 'item', id });
const ids = () => allTabs().map(({ id }) => id);
const covering = () => useTabs.getState().model.maximizedTabsetId;
const active = () => useTabs.getState().active?.id;

let closed: TabData[] = [];
function Closed() {
  closed = useClosedTabs();
  return null;
}

beforeEach(() => {
  fakeEngine();
  fillMemory({ app: {}, workspace: {} });
  const doc = { kind: 'request' as const, ...blankRequest() };
  fillWorld(['a', 'b', 'c'].map((id) => ({ id, doc })));
  render(
    <>
      <Workspace<TabData>
        defaultModel={EMPTY}
        workspaceRef={attachTabs}
        renderTab={(tab, props) => <div {...props}>{tab.data.id}</div>}
        renderTabContent={() => null}
        onModelChanged={(model) => followModel(model)}
      />
      <Closed />
    </>,
  );
});

const open = (...list: string[]) => act(() => list.map((id) => openTab(item(id))));

describe('các tab', () => {
  it('trả lại cách chia khung cũ mà không mất tab mở sau đó', () => {
    open('a', 'b');
    act(() => splitTab(item('b'), 'right'));
    const before = useTabs.getState().model;
    act(joinPanes);
    open('c');
    act(() => removeTab(item('a')));
    act(() => restoreModel(before));
    expect(ids().toSorted()).toEqual(['b', 'c']);
  });

  it('tab mở tạm bị thay thì không tính là tab vừa đóng', () => {
    act(() => openTab(item('a'), { preview: true }));
    act(() => openTab(item('b'), { preview: true }));
    expect(ids()).toEqual(['b']);
    expect(closed).toEqual([]);
    act(() => removeTab(item('b')));
    expect(closed).toEqual([item('b')]);
  });

  it('tới tab ở khung đang bị che thì khung đó phải hiện ra', () => {
    open('a', 'b');
    act(() => splitTab(item('b'), 'right'));
    act(togglePaneSize);
    expect(covering()).toBeTruthy();
    const hidden = active() === 'a' ? 'b' : 'a';
    act(() => goToTab(tabKey(item(active() ?? ''))));
    expect(covering()).toBeTruthy();
    act(() => goToTab(tabKey(item(hidden))));
    expect(covering()).toBeFalsy();
  });

  it('lui và tới theo thứ tự đã xem, mở lại cả tab đã đóng', () => {
    open('a', 'b', 'c');
    act(() => stepVisit(-1));
    expect(active()).toBe('b');
    act(() => removeTab(item('a')));
    act(() => stepVisit(-1));
    expect(active()).toBe('a');
    act(() => stepVisit(1));
    act(() => stepVisit(1));
    expect(active()).toBe('c');
    act(() => stepVisit(1));
    expect(active()).toBe('c');
    act(() => stepVisit(-1));
    open('a');
    act(() => stepVisit(1));
    expect(active()).toBe('a');
  });
});
