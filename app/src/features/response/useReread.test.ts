import { act, renderHook } from '@testing-library/react';
import { expect, test } from 'vitest';
import { usePages } from '../parts/table/pages';
import { useReread } from './useReread';

/** Reads in flight, answered one at a time. */
function reads<T>() {
  const waiting: ((value: T) => void)[] = [];
  return {
    ask: () => new Promise<T>((done) => waiting.push(done)),
    count: () => waiting.length,
    answer: (index: number, value: T) =>
      act(async () => {
        waiting[index]?.(value);
      }),
  };
}

test('a source changing faster than a read still uses every read, without overlapping', async () => {
  const { ask, count, answer } = reads<string>();
  const shown: string[] = [];
  const { rerender, unmount } = renderHook(
    ({ key, version }) =>
      useReread(key, version, async (isGone) => {
        const value = await ask();
        if (!isGone()) shown.push(value);
      }),
    { initialProps: { key: 'a', version: 1 } },
  );
  for (const version of [2, 3, 4]) rerender({ key: 'a', version });
  expect(count()).toBe(1);
  await answer(0, 'lượt một');
  expect(shown).toEqual(['lượt một']);
  expect(count()).toBe(2);
  await answer(1, 'lượt hai');
  expect(count()).toBe(2);

  rerender({ key: 'a', version: 5 });
  rerender({ key: 'b', version: 5 });
  await answer(2, 'của nguồn cũ');
  await answer(3, 'của nguồn mới');
  expect(shown).toEqual(['lượt một', 'lượt hai', 'của nguồn mới']);
  unmount();
  expect(count()).toBe(4);
});

test('a list growing while its last page is read has that page read again', async () => {
  const { ask, count, answer } = reads<string[]>();
  const { result, rerender } = renderHook(({ grown }) => usePages('a', 10, ask, grown), {
    initialProps: { grown: 1 },
  });
  result.current.want(0, 0);
  rerender({ grown: 3 });
  result.current.want(0, 2);
  expect(count()).toBe(1);
  await answer(0, ['một']);
  expect(result.current.at(0)).toBe('một');
  expect(count()).toBe(2);
  await answer(1, ['một', 'hai', 'ba']);
  expect(result.current.at(2)).toBe('ba');
  expect(count()).toBe(2);
});
