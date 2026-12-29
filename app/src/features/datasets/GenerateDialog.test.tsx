import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import { platform } from '@/platform';
import { useTree } from '@/state/tree';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { openGenerate } from './GenerateDialog';

function start(finished: Promise<void> = Promise.resolve()) {
  const engine = fakeEngine({
    'dataset.generate': async ({ name, rows }) => {
      if (name) await finished;
      return {
        seed: 1,
        rows,
        preview: [['KH1']],
        path: name ? `datasets/files/${name}` : null,
      };
    },
    'item.create': () => {
      const node = { id: 'd1', kind: 'dataset', name: 'khach_hang', children: [] };
      useTree.setState(({ nodes }) => ({ nodes: { ...nodes, d1: node as never } }));
      return { id: 'd1' } as never;
    },
  });
  fillWorld();
  render(<DialogHost onBroken={() => {}} />);
  void openGenerate(null);
  return {
    engine,
    /** The calls that write files. */
    written: () => engine.paramsOf('dataset.generate').filter(({ name, to }) => name || to),
  };
}

async function choose(format: string) {
  await userEvent.click(await screen.findByRole('combobox', { name: 'File format' }));
  await userEvent.click(await screen.findByRole('option', { name: format }));
}

test('generating JSON makes the new source read that JSON file', async () => {
  const { engine, written } = start();
  await choose('JSON');
  await userEvent.click(screen.getByRole('button', { name: 'Generate 1,000 rows' }));

  await vi.waitFor(() => expect(engine.paramsOf('item.create')).toHaveLength(1));
  expect(written()).toMatchObject([{ name: 'khach_hang.json' }]);
  expect(engine.paramsOf('item.create')[0]?.doc).toMatchObject({
    sources: [{ path: 'datasets/files/khach_hang.json' }],
  });
});

test('INSERT statements are written to a file the user picks, not made into a source', async () => {
  vi.spyOn(platform, 'pickSavePath').mockResolvedValue('/tmp/khach.sql');
  const { engine, written } = start();
  await choose('SQL INSERT');
  await userEvent.click(screen.getByRole('button', { name: 'Save to file…' }));

  await vi.waitFor(() => expect(written()).toMatchObject([{ to: '/tmp/khach.sql' }]));
  expect(engine.paramsOf('item.create')).toHaveLength(0);
});

test('cancelling midway stops the engine, and no dataset opens afterwards', async () => {
  let finish = () => {};
  const { engine, written } = start(
    new Promise((done) => {
      finish = done;
    }),
  );
  await userEvent.click(await screen.findByRole('button', { name: 'Generate 1,000 rows' }));
  await vi.waitFor(() => expect(written()).toHaveLength(1));

  await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
  expect(engine.paramsOf('dataset.cancel')).toEqual([{ job: written()[0]?.job }]);
  finish();
  await new Promise((done) => setTimeout(done));

  expect(engine.paramsOf('item.create')).toHaveLength(0);
});
