import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';
import { platform } from '@/platform';
import { fakeEngine } from '../../../tests/engine';
import { Page } from './Page';

afterEach(() => void delete platform.inspectVisualizer);

const view = { template: '<b>{{a}}</b>', data: { a: 1 }, options: null };
const name = 'Inspect visualizer page';
const show = () => {
  fakeEngine({ 'visualizer.page': () => ({ name: 'visualizer/1' }) });
  render(<Page id="xem" view={view} />);
  return screen.findByTitle('Visualizer page');
};

test('without developer tools no button is drawn', async () => {
  expect(await show()).toHaveAttribute('sandbox', 'allow-scripts');
  expect(screen.queryByRole('button', { name })).toBeNull();
});

test('a window with developer tools has a button that calls them', async () => {
  const inspect = vi.fn();
  platform.inspectVisualizer = inspect;
  await show();
  await userEvent.click(screen.getByRole('button', { name }));
  expect(inspect).toHaveBeenCalledOnce();
});
