import { Library } from 'lucide-react';
import { beforeEach, expect, test } from 'vitest';
import { fillMemory, recall } from '@/state/memory';
import { fakeEngine } from '../../tests/engine';
import { showArea, toggleArea } from './areas';
import { resetLayout } from './layout';
import { closeSection, isInUse, OPEN_SECTIONS, openSection } from './openSections';
import { register } from './registry';
import { fitting } from './SidebarSections';

const view = (id: string, place: 'section' | 'tab') => ({
  id,
  title: () => id,
  icon: Library,
  order: 1,
  place,
});
register({
  id: 'sections',
  sidebar: [
    view('collections', 'section'),
    view('environments', 'section'),
    view('datasets', 'section'),
    view('history', 'tab'),
  ],
});

const stored = () => recall<string[] | null>(OPEN_SECTIONS, null);

beforeEach(() => {
  fakeEngine({ 'state.set': () => null });
});

test('chưa từng bấm thì mục đang chọn mở cùng Collections, và chưa ghi gì', () => {
  fillMemory({ app: {}, workspace: { sidebar: 'environments' } });
  expect(isInUse('environments')).toBe(true);
  expect(stored()).toBeNull();
  openSection('datasets');
  expect(stored()).toEqual(['collections', 'environments', 'datasets']);
});

test('đi tới một mục gập thì mở nó ra, còn mở lại thanh bên thì không', () => {
  fillMemory({ app: {}, workspace: {} });
  showArea('sidebar', 'environments');
  expect(stored()).toEqual(['collections', 'environments']);
  closeSection('environments');
  toggleArea('sidebar');
  toggleArea('sidebar');
  expect(stored()).toEqual(['collections']);
});

test('đang ở tab Git hay Lịch sử thì không mục gập nào được coi là đang dùng', () => {
  fillMemory({ app: {}, workspace: { sidebar: 'history', [OPEN_SECTIONS]: ['datasets'] } });
  expect(isInUse('datasets')).toBe(false);
});

test('không đủ chỗ thì gập mục lâu chưa đụng tới, chỉ trên màn hình', () => {
  const all = ['collections', 'environments', 'mocks', 'datasets'];
  const open = ['mocks', 'collections', 'datasets'];
  expect([...fitting(open, all, 600)]).toEqual(open);
  expect([...fitting(open, all, 250)]).toEqual(['collections', 'datasets']);
  // Chật mấy cũng còn một mục.
  expect([...fitting(open, all, 40)]).toEqual(['datasets']);
  // Mục đã ẩn khỏi thanh bên thì không tính.
  expect([...fitting(open, ['collections'], 600)]).toEqual(['collections']);
});

test('đặt lại bố cục thì các mục gập về như lúc đầu', () => {
  fillMemory({ app: {}, workspace: { [OPEN_SECTIONS]: ['datasets'] } });
  resetLayout();
  expect(stored()).toBeNull();
});
