import { render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { SendSettings } from '@/engine/api';
import { blankSettings } from '@/state/blank';
import { fakeEngine } from '../../../tests/engine';
import { appSettings, fillWorld } from '../../../tests/world';
import { SettingsEditor } from './SettingsEditor';

const ENCODE = 'Encode special characters in the URL';

beforeEach(() => {
  fakeEngine({ 'settings.defaults': () => appSettings() });
  fillWorld();
});

const app = (change: Partial<SendSettings>) =>
  render(<SettingsEditor settings={{ ...appSettings().send, ...change }} onChange={vi.fn()} />);

const ofRequest = (change: Partial<SendSettings>) =>
  render(
    <SettingsEditor settings={{ ...blankSettings(), ...change }} onChange={vi.fn()} levels={[]} />,
  );

describe('how the URL is encoded', () => {
  it('sits right above the auto-encode switch', () => {
    const { container } = app({});
    const rows = [...container.querySelectorAll<HTMLElement>('[data-setting]')];
    const names = rows.map(({ dataset }) => dataset.setting);
    expect(names[names.indexOf(ENCODE) - 1]).toBe('URL encoding rules');
  });

  it('choosing the old way keeps auto-encode on, locked, with the reason', () => {
    app({ urlRules: 'old', encodeUrl: false });
    const encode = screen.getByRole('switch', { name: /Encode special characters/ });
    expect(encode).toHaveAccessibleName(/The old rules always encode/);
    expect(encode).toBeChecked();
    expect(encode).toHaveAttribute('data-disabled');
  });

  it('on a request, auto-encode locks according to its own old way', () => {
    ofRequest({ urlRules: 'old', encodeUrl: false });
    const encode = screen.getByRole('combobox', { name: ENCODE });
    expect(encode).toBeDisabled();
    expect(encode).toHaveTextContent('On');
  });

  it('a request on the new way can still turn encoding off although the app uses the old way', () => {
    fillWorld([], { send: { ...appSettings().send, urlRules: 'old' } });
    ofRequest({ urlRules: 'new', encodeUrl: false });
    const encode = screen.getByRole('combobox', { name: ENCODE });
    expect(encode).toBeEnabled();
    expect(encode).toHaveTextContent('Off');
  });
});
