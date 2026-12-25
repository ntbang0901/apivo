import { expect, test } from 'vitest';
import type { Doc } from '@/engine/api';
import { fakeEngine } from '../../tests/engine';
import { blankRequest } from './blank';
import { editDoc, useDocs } from './docs';
import { writeNow } from './later';
import { remember } from './memory';
import { openWorkspace } from './session';

test('đổi workspace thì chữ vừa gõ được ghi vào workspace cũ trước đã', async () => {
  const engine = fakeEngine({
    'workspace.open': ({ path }) => ({ id: path, path, name: path }) as never,
    'state.all': () => ({ app: {}, workspace: {} }),
    'draft.list': () => ({}),
    'workspace.tree': () => ({ collections: [], environments: [], nodes: {} }),
    'workspace.recent': () => [],
  });
  await openWorkspace('/cu');
  await writeNow();
  engine.calls.length = 0;
  const doc: Doc = { kind: 'request', ...blankRequest() };
  useDocs.setState({
    docs: { r: { id: 'r', doc, saved: null, parent: null, dirty: false, outside: null } },
  });
  editDoc<'request'>('r', { url: 'https://a.test' });
  remember('tab', 'r');
  await openWorkspace('/moi');

  const writes = engine.calls.filter(({ method }) => /^(draft|state)\.s/.test(method));
  expect(writes.map(({ method, workspace }) => [method, workspace])).toEqual([
    ['draft.save', '/cu'],
    ['state.set', '/cu'],
  ]);
});
