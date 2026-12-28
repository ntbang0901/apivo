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

describe('cách mã hóa URL', () => {
  it('nằm ngay trên công tắc tự mã hóa', () => {
    const { container } = app({});
    const rows = [...container.querySelectorAll<HTMLElement>('[data-setting]')];
    const names = rows.map(({ dataset }) => dataset.setting);
    expect(names[names.indexOf(ENCODE) - 1]).toBe('URL encoding rules');
  });

  it('chọn cách cũ thì công tắc tự mã hóa luôn bật, không gạt được và nói vì sao', () => {
    app({ urlRules: 'old', encodeUrl: false });
    const encode = screen.getByRole('switch', { name: /Encode special characters/ });
    expect(encode).toHaveAccessibleName(/The old rules always encode/);
    expect(encode).toBeChecked();
    expect(encode).toHaveAttribute('data-disabled');
  });

  it('ở request, ô tự mã hóa khóa theo cách cũ của chính nó', () => {
    ofRequest({ urlRules: 'old', encodeUrl: false });
    const encode = screen.getByRole('combobox', { name: ENCODE });
    expect(encode).toBeDisabled();
    expect(encode).toHaveTextContent('On');
  });

  it('request chọn cách mới thì vẫn tự tắt mã hóa được dù app dùng cách cũ', () => {
    fillWorld([], { send: { ...appSettings().send, urlRules: 'old' } });
    ofRequest({ urlRules: 'new', encodeUrl: false });
    const encode = screen.getByRole('combobox', { name: ENCODE });
    expect(encode).toBeEnabled();
    expect(encode).toHaveTextContent('Off');
  });
});
