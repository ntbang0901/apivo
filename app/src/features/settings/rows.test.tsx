import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { register } from '@/shell/registry';
import { fillMemory } from '@/state/memory';
import { useSession } from '@/state/session';
import { openSettings } from '@/state/settingsPage';
import { fakeEngine } from '../../../tests/engine';
import { appSettings, fillWorld } from '../../../tests/world';
import { settings } from '.';
import { SettingsTab } from './SettingsTab';

register(settings);

beforeEach(() => {
  fakeEngine({ 'settings.secrets': () => [], 'settings.defaults': () => appSettings() });
  fillMemory({ app: {}, workspace: {} });
  fillWorld();
  useSession.setState({ workspace: { id: 'w', path: '/w', name: 'W' } as never });
});

const pages = (settings.settings ?? []).filter(({ rows }) => rows);
/** Chỉ để xem, hoặc trùng với một lệnh đã có trong bảng lệnh. */
const NOT_LISTED = [
  "This workspace's history",
  'This workspace',
  'History, cookies, local values and settings',
  'Migrate from Postman or another app',
  'See and restore what you deleted',
  ...(settings.commands ?? []).map(({ title }) => title()),
];

describe('các dòng cài đặt', () => {
  it.each(pages.map((page) => [page.id, page] as const))(
    'bảng lệnh tìm được mọi dòng của trang %s, và chỉ những dòng có thật',
    (_, { component: Page, rows }) => {
      const { container } = render(<Page />);
      const shown = [...container.querySelectorAll<HTMLElement>('[data-setting]')]
        .map(({ dataset }) => dataset.setting ?? '')
        .filter((name) => !NOT_LISTED.includes(name));
      expect(rows?.()).toEqual(shown);
    },
  );

  it('mở thẳng tới một dòng thì con trỏ nằm ở chỗ chỉnh, không ở nút đưa về mặc định', async () => {
    fillWorld([], { editor: { ...appSettings().editor, vim: true } });
    render(<SettingsTab />);
    act(() => openSettings('editor', 'Use Vim keys'));
    await vi.waitFor(() =>
      expect(screen.getByRole('switch', { name: /Use Vim keys/ })).toHaveFocus(),
    );
  });

  it('đang tìm trong trang cài đặt thì vẫn tới được dòng chọn từ bảng lệnh', async () => {
    render(<SettingsTab />);
    await userEvent.type(screen.getByRole('searchbox', { name: 'Search settings' }), 'proxy');
    act(() => openSettings('general', 'Save automatically'));
    await vi.waitFor(() =>
      expect(screen.getByRole('switch', { name: /^Save automatically/ })).toHaveFocus(),
    );
  });
});
