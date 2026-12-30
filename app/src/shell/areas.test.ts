import { renderHook } from '@testing-library/react';
import { Info } from 'lucide-react';
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import { fillMemory } from '@/state/memory';
import { type TabData, useTabs } from '@/state/tabs';
import { fakeEngine } from '../../tests/engine';
import { hasSidePanel, showArea, toggleArea, toggleView, useFolding, useSidePanel } from './areas';
import { isFocusing, toggleFocusMode } from './layout';
import { register } from './registry';

const component = () => null;
register({
  id: 'test',
  sidePanels: [
    {
      id: 'info',
      title: () => 'Thông tin',
      icon: Info,
      order: 1,
      accepts: (tab) => tab?.type === 'item',
      component,
    },
  ],
});

const request: TabData = { type: 'item', id: 'a' };
const settings: TabData = { type: 'settings', id: 'settings' };
const shown = () => renderHook(useSidePanel).result.current[0];

beforeEach(() => {
  fakeEngine({ 'state.set': () => null });
  fillMemory({ app: {}, workspace: {} });
  useTabs.setState({ active: request });
  useFolding.setState({ floating: { sidebar: false, sidePanel: false }, peek: null });
});

test('opening a panel in focus mode leaves focus mode so it can be seen', () => {
  toggleView('sidePanel', 'info');
  toggleFocusMode();
  act(() => toggleView('sidePanel', 'info'));
  expect(isFocusing()).toBe(false);
  expect(shown()).toBe('info');
});

test('with a panel put away in a narrow window, the key shows it, and pressing again hides it', () => {
  showArea('sidePanel', 'info');
  act(() => useFolding.setState({ floating: { sidebar: true, sidePanel: true }, peek: null }));
  expect(shown()).toBeNull();
  act(() => toggleView('sidePanel', 'info'));
  expect(shown()).toBe('info');
  act(() => toggleView('sidePanel', 'info'));
  expect(shown()).toBeNull();
});

test('on a tab with nothing for the right panel it counts as closed, and returns on the old tab', () => {
  showArea('sidePanel', 'info');
  act(() => useTabs.setState({ active: settings }));
  expect(shown()).toBeNull();
  expect(hasSidePanel()).toBe(false);
  toggleArea('sidePanel');
  act(() => useTabs.setState({ active: request }));
  expect(shown()).toBe('info');
});

test('the first opening of the right panel shows variables, later the last viewed panel', () => {
  const panel = { icon: Info, order: 2, accepts: () => true, component };
  register({ id: 'biến', sidePanels: [{ ...panel, id: 'variables', title: () => 'Biến' }] });
  toggleArea('sidePanel');
  expect(shown()).toBe('variables');
  act(() => showArea('sidePanel', 'info'));
  toggleArea('sidePanel');
  expect(shown()).toBeNull();
  toggleArea('sidePanel');
  expect(shown()).toBe('info');
});

test('a section for anywhere is shown with no tab open, and stays shown from tab to tab', () => {
  const talk = { id: 'talk', title: () => 'Trò chuyện', icon: Info, order: 3, component };
  register({ id: 'trò chuyện', sidePanels: [{ ...talk, anywhere: true, accepts: () => true }] });
  act(() => showArea('sidePanel', 'talk'));
  act(() => useTabs.setState({ active: null }));
  expect(shown()).toBe('talk');
  expect(hasSidePanel()).toBe(true);
  act(() => useTabs.setState({ active: settings }));
  expect(shown()).toBe('talk');
});
