import { describe, expect, it } from 'vitest';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { restoreItem } from './actions';

describe('đưa một phần tử về bản cũ', () => {
  it('phần ruột trả về rỗng vẫn tính là đã xong', async () => {
    const engine = fakeEngine();
    fillWorld([]);
    await expect(restoreItem('r1', 'local:2', ['body'])).resolves.toBe(true);
    expect(engine.paramsOf('change.restore')).toEqual([
      { item: 'r1', reference: 'local:2', parts: ['body'] },
    ]);
  });
});
