import { CalendarDays, Play, Server, Square } from 'lucide-react';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import type { Feature } from '@/shell/registry';
import { activeItem } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { MockEditor } from './editor/MockEditor';
import { MocksView, RunningNote, useMockMatches } from './MocksView';
import { makeFromDay, makeMock } from './make';
import { collectionEntries, datasetEntries } from './menu';
import { newMock } from './NewMock';
import { MockResponse, useFromMock } from './ResponsePart';
import { RunMocks } from './RunOptions';
import { MockStatus } from './Status';
import { stopMock, toggleMock, useMocks } from './state';
import { vietnamese } from './vietnamese';

/** Mock của tab đang mở. */
function openedMock(): string | null {
  const id = activeItem();
  return id && useTree.getState().mocks.includes(id) ? id : null;
}

export const mocks: Feature = {
  id: 'mocks',
  vietnamese,
  sidebar: [
    {
      id: 'mocks',
      title: () => 'Mock',
      icon: Server,
      order: 30,
      place: 'section',
      component: MocksView,
      note: RunningNote,
      useMatches: useMockMatches,
    },
  ],
  editors: { mock: MockEditor },
  responseSections: [
    {
      id: 'mock',
      title: () => 'Mock',
      order: 45,
      component: MockResponse,
      useShown: useFromMock,
    },
  ],
  runOptions: [{ id: 'mocks', order: 10, component: RunMocks }],
  status: [{ id: 'mocks', title: () => 'Mock', side: 'left', order: 20, component: MockStatus }],
  creators: [
    {
      id: 'mock',
      title: () => 'Mock',
      icon: Server,
      order: 35,
      command: 'mock.new',
      run: () => void newMock(),
    },
  ],
  itemMenus: [{ id: 'mock', order: 50, entries: collectionEntries }],
  datasetMenus: [{ id: 'mock', order: 50, entries: datasetEntries }],
  sendMenus: [
    {
      id: 'mock',
      order: 20,
      entries: (sends) => {
        const [first] = sends;
        if (!first) return [];
        const chosen = {
          label: t('Build a mock from these sends'),
          icon: Server,
          onSelect: () => void makeMock({ type: 'sends', ids: sends.map(({ id }) => id) }),
        };
        if (sends.length > 1) return [chosen];
        // Từ một dòng thì dựng được cả từ mọi lần gửi trong ngày của nó, khỏi phải chọn từng dòng.
        const day = {
          label: t('Build a mock from all sends of that day'),
          icon: CalendarDays,
          onSelect: () => void makeFromDay(first.at),
        };
        return [chosen, day];
      },
    },
  ],
  commands: [
    {
      id: 'mock.new',
      title: () => t('New mock'),
      icon: Server,
      menu: ['file', 115],
      run: () => void newMock(),
    },
    {
      id: 'mock.toggle',
      title: () => t('Run or stop mock'),
      shortcut: 'Mod+Shift+M',
      icon: Play,
      menu: ['request', 500],
      // Không đứng ở trang mock nào thì mở danh sách để chọn.
      run: () => {
        const id = openedMock();
        if (id) void toggleMock(id);
        else showArea('sidebar', 'mocks');
      },
    },
    {
      id: 'mock.stopAll',
      title: () => t('Stop all mocks'),
      icon: Square,
      enabled: () => useMocks.getState().running.length > 0,
      run: () => Promise.all(useMocks.getState().running.map(({ mock }) => stopMock(mock))),
    },
  ],
};
