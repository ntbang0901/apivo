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

describe('searching the body', () => {
  const TEXT = 'Việt Nam, việt nam, Việtnam (a+b) 🦗 a+b\nNam';

  it('case insensitive unless the user wants it', () => {
    expect(words(TEXT, query('VIỆT'))).toEqual(['Việt', 'việt', 'Việt']);
    expect(words(TEXT, query('việt', { matchCase: true }))).toEqual(['việt']);
  });

  it('whole word is judged by Vietnamese letters', () => {
    expect(words(TEXT, query('việt', { wholeWord: true }))).toEqual(['Việt', 'việt']);
    expect(words('hoà hoàng', query('ho', { wholeWord: true }))).toEqual([]);
  });

  it('special characters only mean something in a regular expression', () => {
    expect(words(TEXT, query('a+b'))).toEqual(['a+b', 'a+b']);
    expect(words(TEXT, query('^nam$', { regexp: true }))).toEqual(['Nam']);
    expect(words('a-b', query('a\\-b', { regexp: true }))).toEqual(['a-b']);
    expect(words('aXb🦗', query('x*', { regexp: true }))).toEqual(['X']);
    expect(() => findAll(TEXT, query('(', { regexp: true }))).toThrow();
  });

  it('stops once there are enough', () => {
    expect(findAll('aaaa', query('a'), 3)).toMatchObject({ more: true });
    expect(findAll('aaa', query('a'), 3)).toMatchObject({ more: false });
  });

  it('goes to the match nearest the cursor, wrapping around', () => {
    const starts = Uint32Array.of(3, 8, 20);
    expect([0, 3, 4, 20, 21].map((at) => nearest(starts, at))).toEqual([0, 0, 1, 2, 0]);
  });
});

describe('indent outline', () => {
  it('knows where each line opens to and at what level', () => {
    const { ends, depths } = outlineOf('{\n  "a": [\n    1,\n\n    2\n  ],\n  "b": {}\n}');
    expect([...ends]).toEqual([8, 6, 0, 0, 0, 0, 0, 0]);
    expect([...depths]).toEqual([0, 1, 2, 0, 2, 1, 1, 0]);
  });

  it('a trailing part with no closing line still folds', () => {
    expect([...outlineOf('a:\n  b:\n    c').ends]).toEqual([4, 4, 0]);
    expect([...outlineOf('').ends]).toEqual([0]);
  });
});

describe('links', () => {
  const urls = (text: string, isMarkup = false) => linksIn(text, 0, isMarkup).map(({ url }) => url);

  it('reads links in JSON, even with escaped slashes', () => {
    expect(urls('{"a":"https:\\/\\/x.vn\\/s\u00e1ch?q=1\\u0026p=2"}')).toEqual([
      'https://x.vn/sách?q=1&p=2',
    ]);
    expect(urls('"http://a.vn/b\\nhttp://c.vn"')).toEqual(['http://a.vn/b', 'http://c.vn']);
  });

  it('does not swallow punctuation or templates that follow', () => {
    expect(urls('Xem (https://a.vn/b_(c)), hoặc https://d.vn/e.')).toEqual([
      'https://a.vn/b_(c)',
      'https://d.vn/e',
    ]);
    expect(urls('https://a.vn/users{/id}')).toEqual(['https://a.vn/users']);
    expect(urls('https:// http://?a ftp://a.vn')).toEqual([]);
  });

  it('only unescapes &amp; in HTML and XML', () => {
    expect(urls('<a href="http://a.vn/?b=1&amp;c=2">', true)).toEqual(['http://a.vn/?b=1&c=2']);
    expect(urls('http://a.vn/?b=1&amp;c=2')).toEqual(['http://a.vn/?b=1&amp;c=2']);
  });
});

describe('reading text on another thread', () => {
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  /** The worker answers at once, except questions containing `mãi`, which hang until dropped. */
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

  it('a runaway expression does not hold up the next search, and typing on does not extend it', async () => {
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

  it('with nothing typed after, it reports taking too long, and other text can still be found', async () => {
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
