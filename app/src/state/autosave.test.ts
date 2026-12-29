import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { type FakeEngine, fakeEngine } from '../../tests/engine';
import { startAutosave } from './autosave';
import { blankEnvironment, blankRequest } from './blank';
import { editDoc, newRequest, openDoc, useDocs } from './docs';
import { useSettings } from './settings';

const doc = { kind: 'environment' as const, ...blankEnvironment('Dev') };

describe('autosave', () => {
  let engine: FakeEngine;
  let stop: () => void;

  beforeEach(async () => {
    vi.useFakeTimers();
    engine = fakeEngine({
      'item.read': ({ id }) =>
        ({ id, kind: 'environment', doc, revision: '1', path: '', ancestors: [] }) as never,
      'item.save': () => ({ revision: '2' }),
    });
    useDocs.setState({ docs: {}, problems: {} });
    useSettings.setState({ autoSave: true });
    stop = startAutosave();
    await openDoc('e');
  });
  afterEach(() => {
    stop();
    vi.useRealTimers();
  });

  const saved = () => engine.paramsOf('item.save').map((params) => params.doc.name);

  it('waits for typing to pause, then saves once', async () => {
    editDoc<'environment'>('e', { name: 'De' });
    await vi.advanceTimersByTimeAsync(600);
    editDoc<'environment'>('e', { name: 'Dev 2' });
    await vi.advanceTimersByTimeAsync(600);
    expect(saved()).toEqual([]);
    await vi.advanceTimersByTimeAsync(600);
    expect(saved()).toEqual(['Dev 2']);
    expect(useDocs.getState().docs.e?.dirty).toBe(false);
  });

  it('off it does not save; turned on it saves what was waiting', async () => {
    useSettings.setState({ autoSave: false });
    editDoc<'environment'>('e', { name: 'Test' });
    await vi.advanceTimersByTimeAsync(5000);
    expect(saved()).toEqual([]);
    useSettings.setState({ autoSave: true });
    await vi.advanceTimersByTimeAsync(2000);
    expect(saved()).toEqual(['Test']);
  });

  it('does not decide for you when the file was changed outside, and leaves unplaced requests alone', async () => {
    editDoc<'environment'>('e', { name: 'Test' });
    useDocs.setState(({ docs }) => ({
      docs: { ...docs, e: { ...(docs.e as NonNullable<typeof docs.e>), outside: 'changed' } },
    }));
    const id = newRequest(blankRequest());
    editDoc<'request'>(id, { url: 'https://a.test' });
    await vi.advanceTimersByTimeAsync(5000);
    expect(saved()).toEqual([]);
  });
});
