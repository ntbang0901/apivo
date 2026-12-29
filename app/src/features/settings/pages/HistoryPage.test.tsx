import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import { useSettings } from '@/state/settings';
import { fakeEngine } from '../../../../tests/engine';
import { fillWorld } from '../../../../tests/world';
import { HistoryPage } from './HistoryPage';

const keep = () => useSettings.getState().history.keep;
let unmount: () => void;

beforeEach(() => {
  fakeEngine({ 'history.usage': () => ({ count: 900, kept: 0, bytes: 10 }) });
  fillWorld();
  ({ unmount } = render(<HistoryPage />));
});

describe('the number of sends kept', () => {
  const field = () => screen.getByLabelText('Number of sends to keep');

  it('half typed has no effect until leaving the field', async () => {
    await userEvent.clear(field());
    await userEvent.type(field(), '5');
    expect(keep()).toBe(1000);
    await userEvent.type(field(), '00');
    expect(keep()).toBe(1000);
    await userEvent.tab();
    expect(keep()).toBe(500);
  });

  it('Enter or closing the tab also finishes typing', async () => {
    await userEvent.clear(field());
    await userEvent.type(field(), '700{Enter}');
    expect(keep()).toBe(700);
    await userEvent.clear(field());
    await userEvent.type(field(), '800');
    unmount();
    expect(keep()).toBe(800);
  });

  it('left empty it keeps the old number', async () => {
    await userEvent.clear(field());
    await userEvent.tab();
    expect(keep()).toBe(1000);
    expect(field()).toHaveValue('1000');
  });
});
