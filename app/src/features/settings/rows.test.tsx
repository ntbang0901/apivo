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
/** View only, or duplicating a command already in the palette. */
const NOT_LISTED = [
  "This workspace's history",
  'This workspace',
  'History, cookies, local values and settings',
  'Migrate from Postman or another app',
  'See and restore what you deleted',
  ...(settings.commands ?? []).map(({ title }) => title()),
];

describe('the settings rows', () => {
  it.each(pages.map((page) => [page.id, page] as const))(
    'the command palette finds every row of page %s, and only rows that exist',
    (_, { component: Page, rows }) => {
      const { container } = render(<Page />);
      const shown = [...container.querySelectorAll<HTMLElement>('[data-setting]')]
        .map(({ dataset }) => dataset.setting ?? '')
        .filter((name) => !NOT_LISTED.includes(name));
      expect(rows?.()).toEqual(shown);
    },
  );

  it('opening straight to a row puts focus on the control, not the reset button', async () => {
    fillWorld([], { editor: { ...appSettings().editor, vim: true } });
    render(<SettingsTab />);
    act(() => openSettings('editor', 'Use Vim keys'));
    await vi.waitFor(() =>
      expect(screen.getByRole('switch', { name: /Use Vim keys/ })).toHaveFocus(),
    );
  });

  it('while searching settings, a row chosen from the palette is still reached', async () => {
    render(<SettingsTab />);
    await userEvent.type(screen.getByRole('searchbox', { name: 'Search settings' }), 'proxy');
    act(() => openSettings('general', 'Save automatically'));
    await vi.waitFor(() =>
      expect(screen.getByRole('switch', { name: /^Save automatically/ })).toHaveFocus(),
    );
  });
});
