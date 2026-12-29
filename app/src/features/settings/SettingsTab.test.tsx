import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import { register } from '@/shell/registry';
import { useSettings } from '@/state/settings';
import { openSettings } from '@/state/settingsPage';
import { fakeEngine } from '../../../tests/engine';
import { appSettings, fillWorld } from '../../../tests/world';
import { settings } from '.';
import { SettingsTab } from './SettingsTab';

register(settings);

const open = async (page: string, change = {}) => {
  fakeEngine({ 'settings.defaults': () => appSettings(), 'settings.secrets': () => [] });
  fillWorld([], change);
  openSettings(page);
  render(<SettingsTab />);
};
const search = (text: string) =>
  userEvent.type(screen.getByRole('searchbox', { name: 'Search settings' }), text);

describe('the settings page', () => {
  beforeEach(() => openSettings('general'));

  it('searching without accents finds rows on other pages, adjustable right there', async () => {
    await open('general');
    await search('quotes');
    const page = screen.getByRole('region', { name: 'Editor' });
    await userEvent.click(within(page).getByRole('switch', { name: 'Close quotes automatically' }));
    expect(useSettings.getState().editor.closeQuotes).toBe(false);
    expect(screen.queryByRole('switch', { name: 'Close brackets automatically' })).toBeNull();
    expect(screen.queryByRole('combobox', { name: 'Interface size' })).toBeNull();
  });

  it('searching a page name shows the whole page, a command name shows its shortcut, and clicking the page name goes there', async () => {
    await open('general');
    await search('redirect');
    expect(screen.getByRole('switch', { name: /^Keep the method/ })).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'Clear search' }));
    await search('xem các phím');
    await userEvent.click(
      within(screen.getByRole('region', { name: 'Shortcuts' })).getByRole('button', {
        name: 'Shortcuts',
      }),
    );
    expect(screen.getByRole('heading', { name: 'Shortcuts' })).toBeVisible();
    expect(screen.getByRole('searchbox', { name: 'Search settings' })).toHaveValue('');
  });

  it('only values differing from default have the mark, and clicking resets', async () => {
    await open('general', { zoom: 150 });
    await userEvent.click(
      await screen.findByRole('button', { name: 'Changed. Reset to default: Interface size' }),
    );
    expect(useSettings.getState().zoom).toBe(100);
    await waitFor(() => expect(screen.queryByRole('button', { name: /^Changed/ })).toBeNull());
  });

  it('request settings also carry the mark when different from default', async () => {
    await open('send', { send: { ...appSettings().send, verifyTls: false, maxRedirects: 3 } });
    await userEvent.click(
      await screen.findByRole('button', { name: /default: Verify the server's certificate/ }),
    );
    expect(useSettings.getState().send.verifyTls).toBe(true);
    expect(useSettings.getState().send.maxRedirects).toBe(3);
  });
});
