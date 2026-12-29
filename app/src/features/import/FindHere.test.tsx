import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';
import type { FoundData } from '@/engine/api';
import { fakeEngine } from '../../../tests/engine';
import { FindHere } from './FindHere';
import { begin, end } from './state';

beforeEach(end);

const searched = ['~/Library/Application Support/Insomnia'];
const place = {
  path: '/nha/Library/Application Support/Insomnia/insomnia.Workspace.db',
  shown: '~/Library/Application Support/Insomnia',
  requests: 12,
  modified: Date.now(),
};

function engine(places: FoundData['places']) {
  return fakeEngine({
    'import.formats': () => [],
    'import.find': ({ look }) => ({ searched, places: look ? places : [] }),
    'import.read': () => ({ files: [], ignored: [], ignoredCount: 0 }),
  });
}

test('says which folders will be read and only searches when pressed', async () => {
  const { calls } = engine([place]);
  render(<FindHere app="insomnia" name="Insomnia" />);
  expect(await screen.findByText(searched[0] as string)).toBeVisible();
  expect(calls.filter(({ method }) => method === 'import.find')).toEqual([
    expect.objectContaining({ params: { app: 'insomnia', look: false } }),
  ]);
});

test('choosing a found place reads it like any source', async () => {
  const user = userEvent.setup();
  const { calls } = engine([place]);
  begin({ page: 'migrate' });
  render(<FindHere app="insomnia" name="Insomnia" />);
  await user.click(screen.getByRole('button', { name: 'Look on this machine: Insomnia' }));
  expect(await screen.findByText(/12 request/)).toBeVisible();
  await user.click(screen.getByRole('button', { name: `Preview ${place.shown}` }));
  expect(calls.find(({ method }) => method === 'import.read')?.params).toMatchObject({
    sources: [{ type: 'path', path: place.path }],
  });
});

test('finding nothing says so plainly', async () => {
  const user = userEvent.setup();
  engine([]);
  render(<FindHere app="insomnia" name="Insomnia" />);
  await user.click(screen.getByRole('button', { name: 'Look on this machine: Insomnia' }));
  expect(await screen.findByRole('status')).toHaveTextContent('No Insomnia data');
});
