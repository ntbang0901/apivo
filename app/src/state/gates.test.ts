import { expect, test, vi } from 'vitest';
import { passGates } from './gates';
import { writeLater, writeNow } from './later';

test('a send waits for what is still being written', async () => {
  let isStored = false;
  writeLater(
    'current a',
    60_000,
    async () => {
      await new Promise((done) => setTimeout(done, 20));
      isStored = true;
    },
    { isSent: true },
  );
  expect(await passGates({ run: {} as never })).toEqual({});
  expect(isStored).toBe(true);
});

test('nothing leaves while a value it reads could not be stored, and it is tried again', async () => {
  const write = vi.fn().mockRejectedValueOnce(new Error('disk full')).mockRejectedValueOnce(null);
  writeLater('current b', 60_000, write, { isSent: true });
  expect(await passGates({ run: {} as never })).toBeNull();
  expect(await passGates({ run: {} as never })).toBeNull();
  write.mockResolvedValue(undefined);
  expect(await passGates({ run: {} as never })).toEqual({});
  expect(write).toHaveBeenCalledTimes(3);
});

test('a write no send reads does not hold it back', async () => {
  writeLater('look', 60_000, () => Promise.reject(new Error('no')));
  expect(await passGates({ run: {} as never })).toEqual({});
  await writeNow();
});
