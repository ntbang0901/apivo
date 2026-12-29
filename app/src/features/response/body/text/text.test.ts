import { afterEach, describe, expect, it, vi } from 'vitest';
import { findAll, nearest, type Query } from './find';
import { linksIn } from './links';
import { outlineOf } from './outline';
import { type Answer, createResponder, type Question, Reader, TooSlow } from './reader';

const query = (text: string, change: Partial<Query> = {}): Query => ({
  text,
  matchCase: false,
  wholeWord: false,
  regexp: false,
  ...change,
});
const words = (text: string, wanted: Query) => {
  const { starts, ends } = findAll(text, wanted);
  return [...starts].map((start, index) => text.slice(start, ends[index]));
};

describe('tìm trong body', () => {
  const TEXT = 'Việt Nam, việt nam, Việtnam (a+b) 🦗 a+b\nNam';

  it('không phân biệt hoa thường trừ khi người dùng muốn', () => {
    expect(words(TEXT, query('VIỆT'))).toEqual(['Việt', 'việt', 'Việt']);
    expect(words(TEXT, query('việt', { matchCase: true }))).toEqual(['việt']);
  });

  it('cả từ tính theo chữ cái tiếng Việt', () => {
    expect(words(TEXT, query('việt', { wholeWord: true }))).toEqual(['Việt', 'việt']);
    expect(words('hoà hoàng', query('ho', { wholeWord: true }))).toEqual([]);
  });

  it('ký tự đặc biệt chỉ có nghĩa trong biểu thức chính quy', () => {
    expect(words(TEXT, query('a+b'))).toEqual(['a+b', 'a+b']);
    expect(words(TEXT, query('^nam$', { regexp: true }))).toEqual(['Nam']);
    expect(words('a-b', query('a\\-b', { regexp: true }))).toEqual(['a-b']);
    expect(words('aXb🦗', query('x*', { regexp: true }))).toEqual(['X']);
    expect(() => findAll(TEXT, query('(', { regexp: true }))).toThrow();
  });

  it('dừng khi đã đủ nhiều', () => {
    expect(findAll('aaaa', query('a'), 3)).toMatchObject({ more: true });
    expect(findAll('aaa', query('a'), 3)).toMatchObject({ more: false });
  });

  it('đi tới kết quả gần con trỏ nhất, hết thì quay lại đầu', () => {
    const starts = Uint32Array.of(3, 8, 20);
    expect([0, 3, 4, 20, 21].map((at) => nearest(starts, at))).toEqual([0, 0, 1, 2, 0]);
  });
});

describe('dáng thụt vào', () => {
  it('biết mỗi dòng mở tới đâu và nằm ở cấp nào', () => {
    const { ends, depths } = outlineOf('{\n  "a": [\n    1,\n\n    2\n  ],\n  "b": {}\n}');
    expect([...ends]).toEqual([8, 6, 0, 0, 0, 0, 0, 0]);
    expect([...depths]).toEqual([0, 1, 2, 0, 2, 1, 1, 0]);
  });

  it('phần cuối không có dòng đóng vẫn gấp được', () => {
    expect([...outlineOf('a:\n  b:\n    c').ends]).toEqual([4, 4, 0]);
    expect([...outlineOf('').ends]).toEqual([0]);
  });
});

describe('đường link', () => {
  const urls = (text: string, isMarkup = false) => linksIn(text, 0, isMarkup).map(({ url }) => url);

  it('đọc được link trong JSON, kể cả khi dấu gạch chéo bị thoát', () => {
    expect(urls('{"a":"https:\\/\\/x.vn\\/s\u00e1ch?q=1\\u0026p=2"}')).toEqual([
      'https://x.vn/sách?q=1&p=2',
    ]);
    expect(urls('"http://a.vn/b\\nhttp://c.vn"')).toEqual(['http://a.vn/b', 'http://c.vn']);
  });

  it('không nuốt dấu câu và khuôn mẫu đứng sau', () => {
    expect(urls('Xem (https://a.vn/b_(c)), hoặc https://d.vn/e.')).toEqual([
      'https://a.vn/b_(c)',
      'https://d.vn/e',
    ]);
    expect(urls('https://a.vn/users{/id}')).toEqual(['https://a.vn/users']);
    expect(urls('https:// http://?a ftp://a.vn')).toEqual([]);
  });

  it('chỉ đổi &amp; trong HTML và XML', () => {
    expect(urls('<a href="http://a.vn/?b=1&amp;c=2">', true)).toEqual(['http://a.vn/?b=1&c=2']);
    expect(urls('http://a.vn/?b=1&amp;c=2')).toEqual(['http://a.vn/?b=1&amp;c=2']);
  });
});

describe('đọc chữ ở luồng khác', () => {
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  /** Worker trả lời ngay, trừ câu hỏi có chữ `mãi` thì kẹt cho tới khi bị bỏ. */
  function useFakeWorker() {
    vi.useFakeTimers();
    const started: { isStuck: boolean }[] = [];
    class FakeWorker {
      onmessage: ((event: { data: Answer }) => void) | null = null;
      isStuck = false;
      private readonly answer = createResponder();
      constructor() {
        started.push(this);
      }
      postMessage(question: Question) {
        if (question.kind === 'find' && question.query.text === 'mãi') this.isStuck = true;
        if (this.isStuck) return;
        const data = this.answer(question);
        queueMicrotask(() => this.onmessage?.({ data }));
      }
      terminate() {
        this.isStuck = true;
      }
    }
    vi.stubGlobal('Worker', FakeWorker);
    return started;
  }

  it('biểu thức chạy mãi không giữ chân lần tìm sau, và gõ tiếp không gia hạn cho nó', async () => {
    const started = useFakeWorker();
    const reader = new Reader(['một hai', ' hai']);
    const lost = [reader.find(query('mãi')), reader.find(query('h'))].map((one) =>
      one.catch((error) => error),
    );
    await vi.advanceTimersByTimeAsync(200);
    const last = reader.find(query('hai'));
    await vi.advanceTimersByTimeAsync(100);
    expect([...(await last).starts]).toEqual([4, 8]);
    expect(started).toHaveLength(2);
    for (const error of await Promise.all(lost)) expect(error).not.toBeInstanceOf(TooSlow);
  });

  it('không ai gõ tiếp thì báo là chạy quá lâu, rồi vẫn tìm được chữ khác', async () => {
    useFakeWorker();
    const reader = new Reader(['một']);
    const stuck = reader.find(query('mãi')).catch((error) => error);
    await vi.advanceTimersByTimeAsync(8000);
    expect(await stuck).toBeInstanceOf(TooSlow);
    expect((await reader.find(query('một'))).starts).toHaveLength(1);
  });

  it('small text is outlined in place without starting a worker', async () => {
    const started = useFakeWorker();
    const reader = new Reader(['{\r\n  "a": 1\r', '\n}']);
    expect(await reader.outline()).toEqual(outlineOf('{\n  "a": 1\n}'));
    expect(started).toHaveLength(0);
  });

  it('after a while idle the worker and its copy of the text are dropped, and search still works', async () => {
    const started = useFakeWorker();
    const reader = new Reader(['một hai']);
    expect((await reader.find(query('hai'))).starts).toHaveLength(1);
    await vi.advanceTimersByTimeAsync(10_000);
    expect(started[0]?.isStuck).toBe(true);
    expect((await reader.find(query('một'))).starts).toHaveLength(1);
    expect(started).toHaveLength(2);
  });

  it('large text is outlined in a worker, which is then dropped', async () => {
    const started = useFakeWorker();
    const reader = new Reader([`a\n  ${'x'.repeat(2 * 1024 * 1024)}`]);
    expect((await reader.outline()).ends[0]).toBe(3);
    expect(started).toHaveLength(1);
    await vi.advanceTimersByTimeAsync(10);
    expect(started[0]?.isStuck).toBe(true);
  });
});
