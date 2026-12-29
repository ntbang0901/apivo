import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';
import { blankCollection, blankRequest } from '@/state/blank';
import { docOf } from '@/state/docs';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../../tests/engine';
import { fillWorld } from '../../../../tests/world';
import { blankConfig } from '../config';
import { changeTab, stateOf } from '../tab';
import { SavedRuns } from './SavedRuns';

beforeEach(() => {
  fakeEngine();
  const quick = blankConfig({ name: 'Nhanh', items: ['xem'], threads: 4 });
  fillWorld([
    {
      id: 'kho',
      open: true,
      doc: { kind: 'collection', ...blankCollection('Kho'), runs: [quick] },
    },
    { id: 'xem', parent: 'kho', doc: { kind: 'request', ...blankRequest({ name: 'View' }) } },
  ]);
  changeTab('kho', { targets: ['kho'], config: blankConfig() });
});

test('choosing a saved run takes both its configuration and its requests', async () => {
  render(<SavedRuns tab="kho" />);
  await userEvent.click(screen.getByRole('button', { name: 'Saved configurations' }));
  await userEvent.click(await screen.findByRole('menuitem', { name: /Nhanh/ }));
  expect(stateOf('kho')).toMatchObject({ targets: ['xem'], config: { threads: 4 } });
  expect(await screen.findByRole('button', { name: 'Nhanh' })).toBeVisible();
});

test('editing the configuration the button says it was edited and offers to save again', async () => {
  changeTab('kho', {
    targets: ['xem'],
    config: blankConfig({ name: 'Nhanh', items: ['xem'], threads: 2 }),
  });
  render(<SavedRuns tab="kho" />);
  await userEvent.click(screen.getByRole('button', { name: 'Nhanh · edited' }));
  expect(await screen.findByRole('menuitem', { name: 'Save changes to “Nhanh”' })).toBeVisible();
});

test('does not allow saving two runs under one name', async () => {
  render(
    <>
      <SavedRuns tab="kho" />
      <DialogHost />
    </>,
  );
  await userEvent.click(screen.getByRole('button', { name: 'Saved configurations' }));
  await userEvent.click(await screen.findByRole('menuitem', { name: 'Save as new…' }));
  await userEvent.type(await screen.findByRole('textbox', { name: 'Name' }), 'Nhanh');
  expect(screen.getByText('This name is taken')).toBeVisible();
  expect(docOf('kho')?.doc).toMatchObject({ runs: [{ name: 'Nhanh' }] });
});
