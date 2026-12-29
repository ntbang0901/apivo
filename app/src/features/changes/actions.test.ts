import { describe, expect, it } from 'vitest';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { restoreItem } from './actions';

describe('taking an item back to an older version', () => {
  it('an empty answer from the engine still counts as done', async () => {
    const engine = fakeEngine();
    fillWorld([]);
    await expect(restoreItem('r1', 'local:2', ['body'])).resolves.toBe(true);
    expect(engine.paramsOf('change.restore')).toEqual([
      { item: 'r1', reference: 'local:2', parts: ['body'] },
    ]);
  });
});
