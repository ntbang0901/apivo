import { expect, test } from 'vitest';
import type { Kind, TreeNode } from '@/engine/api';
import { itemMenu, register } from '@/shell/registry';
import { fillTree } from '@/state/tree';
import { fillWorld } from '../../../tests/world';
import { runner } from '.';

test('a folder with only WebSockets is not offered to run, mixed with requests it still can', () => {
  fillWorld();
  register(runner);
  const node = (id: string, kind: Kind) =>
    ({ id, kind, name: id, parent: null, children: [] }) as unknown as TreeNode;
  const nodes = [node('gia', 'websocket'), node('xem', 'request'), node('thu', 'environment')];
  fillTree({
    collections: [],
    environments: [],
    mocks: [],
    nodes: Object.fromEntries(nodes.map((one) => [one.id, one])),
  });
  const labels = (...ids: string[]) =>
    itemMenu(nodes.filter(({ id }) => ids.includes(id))).flatMap((entry) =>
      entry && typeof entry === 'object' && 'label' in entry ? [entry.label] : [],
    );
  expect(labels('gia')).toEqual([]);
  expect(labels('gia', 'xem')).toEqual(['Run…', 'Run now']);
  expect(labels('xem', 'thu')).toEqual([]);
  // Neighbouring entries all have an icon, so the eye can follow one column of labels.
  const run = itemMenu([node('xem', 'request')]).filter(
    (entry) => entry && typeof entry === 'object' && 'label' in entry,
  );
  expect(run.every((entry) => entry && typeof entry === 'object' && 'icon' in entry)).toBe(true);
});
