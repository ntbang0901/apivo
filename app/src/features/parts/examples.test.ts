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

describe('việc với danh sách ví dụ', () => {
  it('đặt tên theo mã trạng thái, trùng thì thêm số', () => {
    expect(suggestExampleName(200, 'OK', [])).toBe('200 OK');
    expect(suggestExampleName(200, 'OK', [{ name: '200 OK' }, { name: '200 OK 2' }])).toBe(
      '200 OK 3',
    );
    expect(suggestExampleName(0, '', [])).toBe('Ví dụ mới');
  });

  it('thêm ví dụ ghi thẳng vào file, còn chữ đang sửa dở ở request vẫn là chưa lưu', async () => {
    editDoc<'request'>('r', { url: 'https://dang-go.test' });
    expect(await addExample('r', exampleOf('c'))).toBe(true);
    expect(names()).toEqual(['a', 'b', 'c']);
    expect(file.url).toBe('');
    expect(docOf('r')?.doc).toMatchObject({ url: 'https://dang-go.test' });
    expect(docOf('r')?.dirty).toBe(true);
  });

  it('chỉ có một mốc, và hoàn tác thì mốc cũ trở lại', async () => {
    const marks = () => file.examples.map(({ baseline }) => baseline);
    await setBaseline('r', 'a', true);
    expect(marks()).toEqual([true, false]);
    await undoLast();
    expect(marks()).toEqual([false, true]);
  });

  it('bản sao đứng ngay sau và không giành làm mốc', async () => {
    await duplicateExamples('r', ['b']);
    expect(names()).toEqual(['a', 'b', 'b (bản sao)']);
    expect(file.examples[2]?.baseline).toBe(false);
  });

  it('xóa rồi hoàn tác thì ví dụ về đúng chỗ cũ, kể cả khi đã có thêm cái mới', async () => {
    await removeExamples('r', ['a']);
    await addExample('r', exampleOf('c'));
    await undoLast();
    expect(names()).toEqual(['a', 'b', 'c']);
  });

  it('xóa ví dụ đang sửa dở rồi hoàn tác thì chữ chưa lưu cũng về, và vẫn là chưa lưu', async () => {
    editExample('a', { name: 'đang gõ' });
    await removeExamples('r', ['a']);
    await undoLast();
    expect(names()).toEqual(['a', 'b']);
    const open = docOf('r');
    expect(open?.doc).toMatchObject({ examples: [{ name: 'đang gõ' }, { name: 'b' }] });
    expect(open?.dirty).toBe(true);
  });

  it('bấm liền nhiều việc thì việc nào cũng vào file', async () => {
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
    expect(names()).toEqual(['Còn hàng', 'b', 'b (bản sao)']);
    expect(file.examples[0]).toMatchObject({
      baseline: true,
      rules: { ignored: ['$.a', '$.b'] },
    });
  });

  it('mất liên lạc thì chỉ báo một lần, và không nói là đã làm', async () => {
    const told = vi.spyOn(toasts, 'toastError');
    fakeEngine({
      'item.read': () => {
        throw new Error('mất liên lạc');
      },
    });
    expect(await duplicateExamples('r', ['a'])).toEqual([]);
    expect(told).toHaveBeenCalledTimes(1);
  });

  it('request theo bản gốc bắt đầu có ví dụ riêng thì chúng mang ID mới', async () => {
    start({ examples: [exampleOf('a')], link: { to: 'g', own: [] } });
    await addExample('r', exampleOf('c'));
    expect(names()).toEqual(['a', 'c']);
    expect(file.examples.map(({ id }) => id)).not.toContain('a');
    expect(file.link?.own).toContain('examples');
    expect(engine.paramsOf('item.save')).toHaveLength(1);
  });

  it('sửa một ví dụ mượn của bản gốc thì đúng ví dụ đó đổi, và hoàn tác được', async () => {
    start({ examples: [exampleOf('a'), exampleOf('b')], link: { to: 'g', own: [] } });
    await setBaseline('r', 'b', true);
    expect(file.examples.map(({ baseline }) => baseline)).toEqual([false, true]);
    await removeExamples('r', [file.examples[0]?.id ?? '']);
    await undoLast();
    expect(names()).toEqual(['a', 'b']);
  });
});
