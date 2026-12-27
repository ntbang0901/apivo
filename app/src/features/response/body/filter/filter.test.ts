import { describe, expect, it } from 'vitest';
import { shapeOf } from './shape';
import { type FilterLanguage, guessLanguage, suggestionsFor } from './suggest';
import { ExpressionError, inDefaultSpace, parseMarkup, runXPath } from './xpath';

const SHAPE = {
  '': ['items', 'total', 'tác giả'],
  '/items/*': ['id', 'title', 'author'],
  '/items/*/author': ['name'],
};
const names = (text: string, language: FilterLanguage) => {
  const caret = text.includes('|>') ? text.indexOf('|>') : text.length;
  return suggestionsFor(text.replace('|>', ''), caret, language, SHAPE).map(({ label }) => label);
};
const picked = (text: string, language: FilterLanguage, label: string) => {
  const found = suggestionsFor(text, text.length, language, SHAPE).find(
    (one) => one.label === label,
  );
  return found && text.slice(0, found.from) + found.text + text.slice(found.to);
};

describe('gợi ý khóa cho JSONPath', () => {
  it('theo chỗ con trỏ đang đứng', () => {
    expect(names('', 'jsonpath')).toEqual(['items', 'total', 'tác giả']);
    expect(names('$.', 'jsonpath')).toEqual(['items', 'total', 'tác giả']);
    expect(names('$.items[0].t', 'jsonpath')).toEqual(['title', 'author']);
    expect(names("$['items'][*].author.", 'jsonpath')).toEqual(['name']);
    expect(names('$.items[?@.i', 'jsonpath')).toEqual(['id', 'title']);
    expect(names('$.items[?(@.author.', 'jsonpath')).toEqual(['name']);
    expect(names("$.items[?@.tags[0] == ']'].t", 'jsonpath')).toEqual(['title', 'author']);
    expect(names('$.items[?@.id > 1 && @.a', 'jsonpath')).toEqual(['author']);
    expect(names('$..na', 'jsonpath')).toEqual(['name']);
    expect(names('$.total == 1', 'jsonpath')).toEqual([]);
    expect(names('items[*].t', 'jsonpath')).toEqual(['title', 'author']);
    expect(names('items[?@.i', 'jsonpath')).toEqual(['id', 'title']);
  });

  it('tên có dấu cách được viết trong ngoặc', () => {
    expect(picked('$.t', 'jsonpath', 'tác giả')).toBe("$['tác giả']");
    expect(picked('$["t', 'jsonpath', 'total')).toBe('$["total"]');
    expect(picked('', 'jsonpath', 'items')).toBe('$.items');
    expect(picked('$..n', 'jsonpath', 'name')).toBe('$..name');
  });
});

describe('gợi ý khóa cho jq', () => {
  it('đi theo dấu ống và các hàm hay dùng', () => {
    expect(names('.', 'jq')).toEqual(['items', 'total', 'tác giả']);
    expect(names('.items[] | .', 'jq')).toEqual(['id', 'title', 'author']);
    expect(names('.items | map(.author.', 'jq')).toEqual(['name']);
    expect(names('.items[] | select(.id == 1) | .ti', 'jq')).toEqual(['title']);
    expect(names('.items[0].author | .', 'jq')).toEqual(['name']);
    expect(names('[.items[] | {a: .', 'jq')).toEqual(['id', 'title', 'author']);
    expect(picked('.', 'jq', 'tác giả')).toBe('.["tác giả"]');
  });

  it('không chắc đang ở đâu thì gợi ý mọi khóa', () => {
    expect(names('to_entries | .na', 'jq')).toEqual(['name']);
  });
});

describe('đoán ngôn ngữ theo chữ đang gõ', () => {
  it.each([
    '',
    '$',
    '$.items',
    'items[*].title',
    'tác_giả[?@.id > 1]',
    'a.b[*]',
    '[*].id',
    '[0].id',
    "['a b']",
  ])('%j là JSONPath', (text) => expect(guessLanguage(text)).toBe('jsonpath'));
  it.each([
    '.',
    '.items[]',
    'keys',
    'keys[0]',
    'first.title',
    'map(.id)',
    'test("[*]")',
    '[.[] | .id]',
    '["a"]',
  ])('%j là jq', (text) => expect(guessLanguage(text)).toBe('jq'));
});

const BOOKS = `<shop xmlns:x="urn:x"><book id="1"><title>Số đỏ</title></book><book id="2" x:lang="vi"><title>Tắt &amp; đèn</title></book><x:note>ghi</x:note></shop>`;
const xml = (text: string) => parseMarkup(text, false);

describe('XPath', () => {
  it('trả về phần tử, thuộc tính, chữ và số', () => {
    const run = (expression: string) => runXPath(xml(BOOKS), expression);
    expect(run('//title/text()')).toEqual({ text: 'Số đỏ\nTắt & đèn', count: 2 });
    expect(run('/shop/book[2]/@id')).toEqual({ text: '2', count: 1 });
    expect(run('//book[@id=1]/title').text).toContain('<title');
    expect(run('count(//book)')).toEqual({ text: '2', count: 1 });
    expect(run('//x:note/text()').text).toBe('ghi');
    expect(run('//khong').count).toBe(0);
  });

  it('tên trần thấy được thẻ trong không gian tên mặc định', () => {
    const feed = xml('<feed xmlns="http://www.w3.org/2005/Atom"><entry><id>1</id></entry></feed>');
    expect(runXPath(feed, '//entry/id/text()')).toEqual({ text: '1', count: 1 });
    expect(inDefaultSpace('//a[@b="or" and position() > 1]/child::c | x:d')).toBe(
      '//_:a[@b="or" and position() > 1]/child::_:c | x:d',
    );
    expect(inDefaultSpace('or or div div 2')).toBe('_:or or _:div div 2');
  });

  it('chỉ ra dấu chưa có cặp', () => {
    const fails = (expression: string) => {
      try {
        runXPath(xml(BOOKS), expression);
      } catch (error) {
        return (error as ExpressionError).at;
      }
    };
    expect(fails('//book[1')).toBe(6);
    expect(fails('//book[@id="1]')).toBe(11);
    expect(() => xml('<a>')).toThrow(ExpressionError);
  });

  it('chạy trên HTML viết không chặt', () => {
    const page = parseMarkup('<ul><li class=a>Một<li>Hai</ul>', true);
    expect(runXPath(page, '//li/text()').text).toBe('Một\nHai');
    expect(runXPath(page, '//li[@class="a"]').text).toBe('<li class="a">Một</li>');
  });

  it('gợi ý thẻ và thuộc tính có thật', () => {
    const shape = shapeOf(xml(BOOKS));
    const at = (text: string) =>
      suggestionsFor(text, text.length, 'xpath', shape).map(({ label }) => label);
    expect(at('/')).toEqual(['shop']);
    expect(at('/shop/b')).toEqual(['book']);
    expect(at('//book[1]/')).toEqual(['@id', 'title', '@x:lang']);
    expect(at('//book[@')).toEqual(['@id', '@x:lang']);
    expect(at('//ti')).toEqual(['title']);
  });
});
