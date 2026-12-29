import { expect, test, vi } from 'vitest';
import type { Doc } from '@/engine/api';
import { blankRequest } from '@/state/blank';
import { docOf, editDoc, forgetDoc } from '@/state/docs';
import * as toasts from '@/ui/toast';
import { fakeEngine } from '../../tests/engine';
import { fillWorld } from '../../tests/world';
import { dropChanges } from './tabActions';

test('discarding changes then undoing brings the old text back, even after the tab was closed', async () => {
  const told = vi.spyOn(toasts, 'toast');
  const inFile: Doc = { kind: 'request', ...blankRequest({ url: 'https://a.test' }) };
  fakeEngine({ 'item.read': () => ({ doc: inFile, revision: '1' }) as never });
  fillWorld([{ id: 'a', doc: inFile, open: true }]);
  editDoc<'request'>('a', { url: 'https://dang-go.test' });
  await dropChanges('a');
  expect(docOf('a')).toMatchObject({ dirty: false, doc: { url: 'https://a.test' } });
  forgetDoc('a');
  told.mock.lastCall?.[1]?.action?.run();
  expect(docOf('a')).toMatchObject({ dirty: true, doc: { url: 'https://dang-go.test' } });
});
