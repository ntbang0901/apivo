import { beforeEach, expect, it } from 'vitest';
import type { DatasetDoc, FileChange, PartChange } from '@/engine/api';
import { grouped } from '@/features/git/groups';
import { describePart } from '@/features/parts/changes/describe';
import { describePlace, openHit } from '@/features/parts/openHit';
import { parentForNew } from '@/features/request/start';
import { search } from '@/features/search';
import { kindName } from '@/features/trash/when';
import { register } from '@/shell/registry';
import { useTarget } from '@/state/reveal';
import { useTabs } from '@/state/tabs';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { datasets } from './index';
import { pickedOf } from './state';

register(datasets, search);

const doc: { kind: 'dataset' } & DatasetDoc = {
  kind: 'dataset',
  name: 'Khách',
  description: '',
  sources: [{ id: 's1', name: 'khach', kind: 'file', path: 'datasets/files/khach.csv' }],
  views: [
    { id: 'v1', name: 'tất cả', description: '', query: 'SELECT * FROM khach' },
    { id: 'v2', name: 'ở tỉnh', description: '', query: 'SELECT 1 WHERE o = {{tinh}}' },
  ],
};
const hit = {
  place: 'body' as const,
  pointer: '/views/1/query',
  names: ['ở tỉnh'],
  line: null,
  from: 19,
  to: 23,
};

beforeEach(() => {
  fakeEngine({});
  fillWorld([{ id: 'd1', doc, open: true }]);
});

it('a variable use in SQL names the view, and clicking it opens that view', async () => {
  expect(describePlace(hit)).toBe('View · ở tỉnh');
  await openHit({ id: 'd1', kind: 'dataset', name: 'Khách' }, hit);
  expect(pickedOf('d1')).toEqual({ kind: 'view', id: 'v2' });
  expect(useTarget.getState().target).toMatchObject({ id: 'd1', pointer: '/views/1/query' });
});

it('creating a request while a dataset is open does not put it inside the dataset', () => {
  useTabs.setState({ active: { type: 'item', id: 'd1' } });
  expect(parentForNew()).toBeNull();
});

it('Git groups a dataset with its data file, and trash and history name it in words', () => {
  const change = (kind: FileChange['kind'], path: string): FileChange => ({
    key: path,
    item: null,
    kind,
    name: path,
    method: null,
    trail: [],
    action: 'added',
    own: true,
    paths: [path],
    parts: [],
    broken: false,
    unreadable: false,
  });
  const groups = grouped([
    change('dataset', 'datasets/khach.yaml'),
    change(null, 'datasets/files/khach.csv'),
    change(null, 's1post.yaml'),
  ]);
  expect(groups.map(({ name, changes }) => [name, changes.length])).toEqual([
    ['Data', 2],
    ['Workspace', 1],
  ]);
  expect(kindName('dataset')).toBe('Dataset');
  const part = (change: Partial<PartChange>) =>
    describePart({ part: 'views', kind: 'changed', name: null, lines: null, ...change });
  expect(part({ name: 'ở tỉnh' })).toBe('Views: changed ở tỉnh');
  expect(part({ part: 'sources', kind: 'added', name: 'khach' })).toBe('Sources: added khach');
});
