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

/** Phần ruột mà mỗi câu trả lời chờ tới khi test cho đi. */
function slowEngine() {
  const answers: ((tree: TreeView) => void)[] = [];
  const engine = fakeEngine({
    'workspace.tree': () => new Promise<TreeView>((resolve) => answers.push(resolve)),
  });
  return { ...engine, answers };
}

test('nhiều tin tới cùng lúc thì đọc lại cây đúng hai lần, lần sau luôn mới hơn', async () => {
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

test('câu trả lời về muộn không đè lên cây của workspace vừa mở', async () => {
  const { answers } = slowEngine();
  const late = reloadTree();
  await vi.waitFor(() => expect(answers).toHaveLength(1));
  fillTree(treeOf('moi'));
  answers[0]?.(treeOf('cu'));
  await late;
  expect(useTree.getState().collections).toEqual(['moi']);
});

test('không đọc được cây một lần thì lần sau vẫn đọc', async () => {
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

test('đợi cây tới khi thấy phần tử vừa tạo', async () => {
  fillTree(treeOf('a'));
  const seen = vi.fn();
  void whenTree(() => useTree.getState().collections.includes('b')).then(seen);
  fillTree(treeOf('a', 'c'));
  await Promise.resolve();
  expect(seen).not.toHaveBeenCalled();
  fillTree(treeOf('a', 'b', 'c'));
  await vi.waitFor(() => expect(seen).toHaveBeenCalledWith(true));
});

test('tin báo cây đổi mà lạc thì không đợi mãi', async () => {
  vi.useFakeTimers();
  const waiting = whenTree(() => false);
  await vi.advanceTimersByTimeAsync(2000);
  await expect(waiting).resolves.toBe(false);
  vi.useRealTimers();
});
