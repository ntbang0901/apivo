import { expect, test } from 'vitest';
import type { MenuEntry } from '@/ui/Menu';
import { exampleEntries } from './menus';

const labels = (entries: MenuEntry[]) =>
  entries.flatMap((entry) =>
    entry && typeof entry === 'object' && 'onSelect' in entry ? [entry.label] : [],
  );

test('where there is already a Try button the example menu does not repeat it', () => {
  expect(labels(exampleEntries('yeu-cau', ['vi-du']))).toEqual(['Try it', 'Set as baseline']);
  expect(labels(exampleEntries('yeu-cau', ['vi-du'], { hasTryButton: true }))).toEqual([
    'Set as baseline',
  ]);
});
