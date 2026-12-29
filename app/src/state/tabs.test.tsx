import { act, render } from '@testing-library/react';
import { Workspace, type WorkspaceNode } from 'react-resizable-panels';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fakeEngine } from '../../tests/engine';
import { fillWorld } from '../../tests/world';
import { blankRequest } from './blank';
import { useClosedTabs } from './closedTabs';
import { openDoc } from './docs';
import { fillMemory } from './memory';
import { joinPanes, restoreModel, splitTab, togglePaneSize } from './panes';
import { sendRequest } from './send';
import {
  allTabs,
  attachTabs,
  columnsOf,
  cornerSet,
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

describe('the tabs', () => {
  it('restoring the old split does not lose tabs opened since', () => {
    open('a', 'b');
    act(() => splitTab(item('b'), 'right'));
    const before = useTabs.getState().model;
    act(joinPanes);
    open('c');
    act(() => removeTab(item('a')));
    act(() => restoreModel(before));
    expect(ids().toSorted()).toEqual(['b', 'c']);
  });

  it('a replaced preview tab does not count as recently closed', () => {
    act(() => openTab(item('a'), { preview: true }));
    act(() => openTab(item('b'), { preview: true }));
    expect(ids()).toEqual(['b']);
    expect(closed).toEqual([]);
    act(() => removeTab(item('b')));
    expect(closed).toEqual([item('b')]);
  });

  it('going to a tab in a hidden pane brings that pane into view', () => {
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

  it('back and forward follow the viewing order and reopen closed tabs', () => {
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

  it('closing a tab before the headers arrive stops the stream that follows', async () => {
    const engine = fakeEngine({
      'item.read': () => ({ doc: { kind: 'request', ...blankRequest() }, revision: '1' }) as never,
      'request.send': () => new Promise<never>(() => {}),
    });
    open('a', 'b');
    await act(() => Promise.all(['a', 'b'].map(openDoc)));
    for (const id of ['a', 'b']) void sendRequest(id);
    await vi.waitFor(() => expect(engine.paramsOf('request.send')).toHaveLength(2));
    const [first, second] = engine.paramsOf('request.send').map(({ send }) => send);
    const arrive = (send = '') =>
      engine.emit({
        type: 'receiving',
        status: 200,
        ...{ send, id: 'r', turn: 1, bytes: 9, events: 1, done: false },
      });
    act(() => removeTab(item('a')));
    expect(engine.paramsOf('request.stop')).toEqual([]);
    act(() => {
      arrive(first);
      arrive(second);
      arrive(first);
    });
    expect(engine.paramsOf('request.stop')).toEqual([{ send: first }]);
  });
});

describe('the tab pane in the top corner', () => {
  const leaf = (id: string) => ({ type: 'tabset' as const, id, tabs: [] });
  const split = (
    orientation: 'horizontal' | 'vertical',
    ...children: WorkspaceNode<TabData>[]
  ) => ({
    type: 'split' as const,
    id: `${orientation}-${children.length}`,
    orientation,
    children,
  });
  const model = (root: WorkspaceNode<TabData>, maximizedTabsetId?: string) => ({
    version: 1 as const,
    root,
    ...(maximizedTabsetId ? { maximizedTabsetId } : {}),
  });

  it('is the topmost pane touching that edge', () => {
    const tree = split(
      'horizontal',
      split('vertical', leaf('trái trên'), leaf('trái dưới')),
      split('vertical', leaf('phải trên'), leaf('phải dưới')),
    );
    expect(cornerSet(model(tree), 'right')).toBe('phải trên');
    expect(cornerSet(model(tree), 'left')).toBe('trái trên');
    expect(cornerSet(model(leaf('một')), 'right')).toBe('một');
  });

  it('counts panes side by side, stacked panes count once', () => {
    const tree = split(
      'horizontal',
      split('vertical', leaf('a'), leaf('b')),
      split('horizontal', leaf('c'), leaf('d')),
    );
    expect(columnsOf(model(tree))).toBe(3);
    expect(columnsOf(model(tree, 'a'))).toBe(1);
  });

  it('a maximized pane sits in both corners', () => {
    const tree = split('horizontal', leaf('a'), leaf('b'));
    expect(cornerSet(model(tree, 'a'), 'right')).toBe('a');
    expect(cornerSet(model(tree, 'a'), 'left')).toBe('a');
  });
});
