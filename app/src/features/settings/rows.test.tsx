import { act, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { register } from '@/shell/registry';
import { fillMemory } from '@/state/memory';
import { useSession } from '@/state/session';
import { openSettings } from '@/state/settingsPage';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { settings } from '.';
import { SettingsTab } from './SettingsTab';

register(settings);

beforeEach(() => {
  fakeEngine({ 'settings.secrets': () => [] });
  fillMemory({ app: {}, workspace: {} });
  fillWorld();
  useSession.setState({ workspace: { id: 'w', path: '/w', name: 'W' } as never });
});

const pages = (settings.settings ?? []).filter(({ rows }) => rows);

describe('các dòng cài đặt', () => {
  it.each(pages.map((page) => [page.id, page] as const))(
    'trang %s có đủ những dòng mà bảng lệnh tìm tới',
    (_, { component: Page, rows }) => {
      const { container } = render(<Page />);
      const shown = [...container.querySelectorAll<HTMLElement>('[data-setting]')].map(
        ({ dataset }) => dataset.setting,
      );
      expect(shown).toEqual(expect.arrayContaining(rows?.() ?? []));
    },
  );

  it('mở thẳng tới một dòng thì con trỏ nằm ở chỗ chỉnh của dòng đó', async () => {
    render(<SettingsTab />);
    act(() => openSettings('editor', 'Dùng phím của Vim'));
    await vi.waitFor(() =>
      expect(screen.getByRole('switch', { name: /Dùng phím của Vim/ })).toHaveFocus(),
    );
  });
});
