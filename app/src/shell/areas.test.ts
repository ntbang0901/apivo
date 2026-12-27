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

test('mở một khung trong lúc tập trung thì thôi tập trung, để thấy được nó', () => {
  toggleView('sidePanel', 'info');
  toggleFocusMode();
  act(() => toggleView('sidePanel', 'info'));
  expect(isFocusing()).toBe(false);
  expect(shown()).toBe('info');
});

test('cửa sổ hẹp đang cất khung đi thì bấm phím là hiện nó ra, bấm nữa mới cất', () => {
  showArea('sidePanel', 'info');
  act(() => useFolding.setState({ floating: { sidebar: true, sidePanel: true }, peek: null }));
  expect(shown()).toBeNull();
  act(() => toggleView('sidePanel', 'info'));
  expect(shown()).toBe('info');
  act(() => toggleView('sidePanel', 'info'));
  expect(shown()).toBeNull();
});

test('tab không có gì cho khung phải thì khung coi như đóng, quay lại tab cũ thì hiện lại', () => {
  showArea('sidePanel', 'info');
  act(() => useTabs.setState({ active: settings }));
  expect(shown()).toBeNull();
  expect(hasSidePanel()).toBe(false);
  toggleArea('sidePanel');
  act(() => useTabs.setState({ active: request }));
  expect(shown()).toBe('info');
});

test('mở khung phải lần đầu thì thấy các biến, sau đó thì thấy khung xem gần nhất', () => {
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
