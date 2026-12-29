import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Doc, RequestDoc } from '@/engine/api';
import { EngineError } from '@/engine/client';
import { blankRequest } from '@/state/blank';
import { docOf, editDoc } from '@/state/docs';
import { editExample } from '@/state/examples';
import * as toasts from '@/ui/toast';
import { fakeEngine } from '../../../tests/engine';
import { exampleOf } from '../../../tests/examples';
import { fillWorld } from '../../../tests/world';
import {
  addExample,
  amendExample,
  duplicateExamples,
  removeExamples,
  renameExample,
  setBaseline,
  suggestExampleName,
} from './examples';
import { undoLast } from './undo';

let file: Extract<Doc, { kind: 'request' }>;
let engine: ReturnType<typeof fakeEngine>;

function start(some: Partial<RequestDoc>) {
  file = { kind: 'request', ...blankRequest(some) };
  let revision = 1;
  engine = fakeEngine({
    'item.read': ({ id }) => ({
      id,
      kind: 'request',
      doc: file,
      revision: String(revision),
      path: '',
      ancestors: [],
    }),
    'item.save': ({ doc, revision: known }) => {
      if (known !== String(revision)) {
        throw new EngineError({ code: 'conflict', message: 'file đã đổi', detail: null });
      }
      file = doc as typeof file;
      revision += 1;
      return { revision: String(revision) };
    },
  });
  fillWorld([{ id: 'r', open: true, doc: file }]);
}
const names = () => file.examples.map(({ name }) => name);

beforeEach(() => start({ examples: [exampleOf('a'), exampleOf('b', { baseline: true })] }));

describe('working with the example list', () => {
  it('names by status code, adding a number on clashes', () => {
    expect(suggestExampleName(200, 'OK', [])).toBe('200 OK');
    expect(suggestExampleName(200, 'OK', [{ name: '200 OK' }, { name: '200 OK 2' }])).toBe(
      '200 OK 3',
    );
    expect(suggestExampleName(0, '', [])).toBe('New example');
  });

  it('adding an example writes straight to the file, while half edits in the request stay unsaved', async () => {
    editDoc<'request'>('r', { url: 'https://dang-go.test' });
    expect(await addExample('r', exampleOf('c'))).toBe(true);
    expect(names()).toEqual(['a', 'b', 'c']);
    expect(file.url).toBe('');
    expect(docOf('r')?.doc).toMatchObject({ url: 'https://dang-go.test' });
    expect(docOf('r')?.dirty).toBe(true);
  });

  it('there is only one baseline, and undo brings the old one back', async () => {
    const marks = () => file.examples.map(({ baseline }) => baseline);
    await setBaseline('r', 'a', true);
    expect(marks()).toEqual([true, false]);
    await undoLast();
    expect(marks()).toEqual([false, true]);
  });

  it('a copy sits right after and does not take over as baseline', async () => {
    await duplicateExamples('r', ['b']);
    expect(names()).toEqual(['a', 'b', 'b (copy)']);
    expect(file.examples[2]?.baseline).toBe(false);
  });

  it('delete then undo puts an example back where it was, even with new ones added', async () => {
    await removeExamples('r', ['a']);
    await addExample('r', exampleOf('c'));
    await undoLast();
    expect(names()).toEqual(['a', 'b', 'c']);
  });

  it('deleting a half-edited example then undoing brings back the unsaved text, still unsaved', async () => {
    editExample('a', { name: 'đang gõ' });
    await removeExamples('r', ['a']);
    await undoLast();
    expect(names()).toEqual(['a', 'b']);
    const open = docOf('r');
    expect(open?.doc).toMatchObject({ examples: [{ name: 'đang gõ' }, { name: 'b' }] });
    expect(open?.dirty).toBe(true);
  });

  it('several actions pressed in a row all reach the file', async () => {
    const ignore = (place: string) =>
      amendExample('r', 'a', ({ rules }) => ({
        rules: { ...rules, ignored: [...rules.ignored, place] },
      }));
    await Promise.all([
      renameExample('r', 'a', 'Còn hàng'),
      setBaseline('r', 'a', true),
      ignore('$.a'),
      ignore('$.b'),
      duplicateExamples('r', ['b']),
    ]);
    expect(names()).toEqual(['Còn hàng', 'b', 'b (copy)']);
    expect(file.examples[0]).toMatchObject({
      baseline: true,
      rules: { ignored: ['$.a', '$.b'] },
    });
  });

  it('a lost connection reports once, without claiming it was done', async () => {
    const told = vi.spyOn(toasts, 'toastError');
    fakeEngine({
      'item.read': () => {
        throw new Error('mất liên lạc');
      },
    });
    expect(await duplicateExamples('r', ['a'])).toEqual([]);
    expect(told).toHaveBeenCalledTimes(1);
  });

  it('when a linked request starts having its own examples they get new IDs', async () => {
    start({ examples: [exampleOf('a')], link: { to: 'g', own: [] } });
    await addExample('r', exampleOf('c'));
    expect(names()).toEqual(['a', 'c']);
    expect(file.examples.map(({ id }) => id)).not.toContain('a');
    expect(file.link?.own).toContain('examples');
    expect(engine.paramsOf('item.save')).toHaveLength(1);
  });

  it('editing an example borrowed from the original changes that one, and can be undone', async () => {
    start({ examples: [exampleOf('a'), exampleOf('b')], link: { to: 'g', own: [] } });
    await setBaseline('r', 'b', true);
    expect(file.examples.map(({ baseline }) => baseline)).toEqual([false, true]);
    await removeExamples('r', [file.examples[0]?.id ?? '']);
    await undoLast();
    expect(names()).toEqual(['a', 'b']);
  });
});
