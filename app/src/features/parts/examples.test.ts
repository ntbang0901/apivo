import { beforeEach, describe, expect, it } from 'vitest';
import type { Doc, RequestDoc } from '@/engine/api';
import { blankRequest } from '@/state/blank';
import { docOf, editDoc } from '@/state/docs';
import { fakeEngine } from '../../../tests/engine';
import { exampleOf } from '../../../tests/examples';
import { fillWorld } from '../../../tests/world';
import {
  addExample,
  duplicateExamples,
  removeExamples,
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
    'item.save': ({ doc }) => {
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

  it('request theo bản gốc bắt đầu có ví dụ riêng thì chúng mang ID mới', async () => {
    start({ examples: [exampleOf('a')], link: { to: 'g', own: [] } });
    await addExample('r', exampleOf('c'));
    expect(names()).toEqual(['a', 'c']);
    expect(file.examples.map(({ id }) => id)).not.toContain('a');
    expect(file.link?.own).toContain('examples');
    expect(engine.paramsOf('item.save').length).toBeGreaterThan(0);
  });
});
