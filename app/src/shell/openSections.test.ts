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

test('never clicked, the selected section opens with Collections and nothing is written yet', () => {
  fillMemory({ app: {}, workspace: { sidebar: 'environments' } });
  expect(isInUse('environments')).toBe(true);
  expect(stored()).toBeNull();
  openSection('datasets');
  expect(stored()).toEqual(['collections', 'environments', 'datasets']);
});

test('going to a collapsed section opens it, while reopening the sidebar does not', () => {
  fillMemory({ app: {}, workspace: {} });
  showArea('sidebar', 'environments');
  expect(stored()).toEqual(['collections', 'environments']);
  closeSection('environments');
  toggleArea('sidebar');
  toggleArea('sidebar');
  expect(stored()).toEqual(['collections']);
});

test('on the Git or History tab no collapsible section counts as in use', () => {
  fillMemory({ app: {}, workspace: { sidebar: 'history', [OPEN_SECTIONS]: ['datasets'] } });
  expect(isInUse('datasets')).toBe(false);
});

test('without room, the least recently used section collapses, on screen only', () => {
  const all = ['collections', 'environments', 'mocks', 'datasets'];
  const open = ['mocks', 'collections', 'datasets'];
  expect([...fitting(open, all, 600)]).toEqual(open);
  expect([...fitting(open, all, 250)]).toEqual(['collections', 'datasets']);
  // However tight, one section remains.
  expect([...fitting(open, all, 40)]).toEqual(['datasets']);
  // Sections hidden from the sidebar do not count.
  expect([...fitting(open, ['collections'], 600)]).toEqual(['collections']);
});

test('resetting the layout returns sections to how they were at first', () => {
  fillMemory({ app: {}, workspace: { [OPEN_SECTIONS]: ['datasets'] } });
  resetLayout();
  expect(stored()).toBeNull();
});
