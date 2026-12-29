import { beforeEach, describe, expect, it } from 'vitest';
import { passGates } from '@/state/gates';
import { fillMemory, recall } from '@/state/memory';
import { fakeEngine } from '../../../tests/engine';
import { openSample } from './sample';

let engine: ReturnType<typeof fakeEngine>;
const sending = (url: string) => passGates({ send: { doc: { kind: 'request', url } } as never });

beforeEach(() => {
  fillMemory({ app: {}, workspace: {} });
  engine = fakeEngine({
    'intro.sample': ({ port }) => ({ url: `http://127.0.0.1:${port ?? 52011}` }),
  });
});

describe('the server for the first request', () => {
  it('remembers the port, and resending after reopening starts the server on that port', async () => {
    expect(await openSample()).toBe('http://127.0.0.1:52011');
    expect(recall('introSample', null, 'app')).toBe(52011);
    await sending('http://127.0.0.1:52011/xin-chao?ten=ban');
    expect(engine.paramsOf('intro.sample')).toEqual([{}, { port: 52011 }]);
  });

  it.each(['', '?ten=ban', '/'])(
    'still starts the server when the path is trimmed to "%s"',
    async (rest) => {
      await openSample();
      await sending(`http://127.0.0.1:52011${rest}`);
      expect(engine.paramsOf('intro.sample')).toHaveLength(2);
    },
  );

  it('sending elsewhere opens nothing on the machine', async () => {
    await sending('http://127.0.0.1:52011/xin-chao');
    await openSample();
    await sending('https://api.test/xin-chao');
    await sending('http://127.0.0.1:520110/');
    expect(engine.paramsOf('intro.sample')).toEqual([{}]);
  });
});
