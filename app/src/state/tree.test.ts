import { expect, test, vi } from 'vitest';
import type { TreeView } from '@/engine/api';
import { fakeEngine } from '../../tests/engine';
import { fillTree, reloadTree, useTree, whenTree } from './tree';

const treeOf = (...collections: string[]): TreeView => ({
  collections,
  environments: [],
  mocks: [],
  nodes: {},
});

/** An engine whose every answer waits until the test releases it. */
function slowEngine() {
  const answers: ((tree: TreeView) => void)[] = [];
  const engine = fakeEngine({
    'workspace.tree': () => new Promise<TreeView>((resolve) => answers.push(resolve)),
  });
  return { ...engine, answers };
}

test('news arriving together rereads the tree exactly twice, the second always newer', async () => {
  const { answers, emit } = slowEngine();
  for (const id of ['a', 'b', 'c', 'd']) {
    emit({ type: 'itemsChanged', added: [id], changed: [], removed: [], moved: false });
  }
  await vi.waitFor(() => expect(answers).toHaveLength(1));
  answers[0]?.(treeOf('a'));
  await vi.waitFor(() => expect(answers).toHaveLength(2));
  answers[1]?.(treeOf('a', 'b', 'c', 'd'));
  await vi.waitFor(() => expect(useTree.getState().collections).toEqual(['a', 'b', 'c', 'd']));
  expect(answers).toHaveLength(2);
});

test("an answer arriving late does not overwrite the newly opened workspace's tree", async () => {
  const { answers } = slowEngine();
  const late = reloadTree();
  await vi.waitFor(() => expect(answers).toHaveLength(1));
  fillTree(treeOf('moi'));
  answers[0]?.(treeOf('cu'));
  await late;
  expect(useTree.getState().collections).toEqual(['moi']);
});

test('failing to read the tree once still reads next time', async () => {
  let isDown = true;
  fakeEngine({
    'workspace.tree': () => {
      if (isDown) throw new Error('đứt');
      return treeOf('a');
    },
  });
  await expect(reloadTree()).rejects.toThrow('đứt');
  isDown = false;
  await reloadTree();
  expect(useTree.getState().collections).toEqual(['a']);
});

test('news arriving just as the folder was moved away raises no second error', async () => {
  const unheard = vi.fn();
  process.on('unhandledRejection', unheard);
  const { emit, paramsOf } = fakeEngine({
    'workspace.tree': () => Promise.reject(new Error('không thấy thư mục')),
    'workspace.nodes': () => Promise.reject(new Error('không thấy thư mục')),
  });
  emit({ type: 'itemsChanged', added: ['a'], changed: [], removed: [], moved: false });
  await vi.waitFor(() => expect(paramsOf('workspace.tree')).toHaveLength(1));
  emit({ type: 'resync' });
  await vi.waitFor(() => expect(paramsOf('workspace.tree')).toHaveLength(2));
  emit({ type: 'itemsChanged', added: [], changed: ['a'], removed: [], moved: false });
  await vi.waitFor(() => expect(paramsOf('workspace.nodes')).toHaveLength(1));
  await new Promise((done) => setTimeout(done, 20));
  process.off('unhandledRejection', unheard);
  expect(unheard).not.toHaveBeenCalled();
});

test('waits for the tree to show the just created item', async () => {
  fillTree(treeOf('a'));
  const seen = vi.fn();
  void whenTree(() => useTree.getState().collections.includes('b')).then(seen);
  fillTree(treeOf('a', 'c'));
  await Promise.resolve();
  expect(seen).not.toHaveBeenCalled();
  fillTree(treeOf('a', 'b', 'c'));
  await vi.waitFor(() => expect(seen).toHaveBeenCalledWith(true));
});

test('a lost tree change event does not mean waiting forever', async () => {
  vi.useFakeTimers();
  const waiting = whenTree(() => false);
  await vi.advanceTimersByTimeAsync(2000);
  await expect(waiting).resolves.toBe(false);
  vi.useRealTimers();
});
