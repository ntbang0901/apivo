import { describe, expect, it } from 'vitest';
import { check, isUnfinished } from './check';

const fixed = (text: string) => {
  const fix = check(text)?.fix;
  return fix ? text.slice(0, fix.from) + fix.insert + text.slice(fix.to) : null;
};

describe('checking JSON as it is typed', () => {
  it.each([
    '',
    '  ',
    '{}',
    '[]',
    '1',
    '-1.5e3',
    '"a"',
    '{"a":1,"b":[true,null,{"c":"x\\"y"}]}',
    '{"id": {{id}}, "n": "{{name}}", {{key}}: 1}',
    '[{{a}},{{b}}]',
    '{{all}}',
    '{"n": 1{{x}}0}',
    '{\n // ghi chú\n "a": 1 /* x */\n}',
    '{"a":"b\\\\"}',
    '{"u":"http://a/b"}',
    '{"số": 9007199254740993, "vui": "🍊"}',
  ])('accepts %j', (text) => {
    expect(check(text)).toBeNull();
  });

  it.each([
    ['{"a": 1 "b": 2}', 'comma', '{"a": 1, "b": 2}'],
    ['{"a": 1,}', 'extra', '{"a": 1}'],
    ['[1 2]', 'comma', '[1, 2]'],
    ['{"a" 1}', 'colon', '{"a": 1}'],
    ['{a: 1}', 'key', '{"a": 1}'],
    ["{'a': 1}", 'quote', '{"a": 1}'],
    ['{"a": True}', 'word', '{"a": true}'],
    ['{"a": hi}', 'word', '{"a": "hi"}'],
    ['{"a": [1, 2', 'unclosed', '{"a": [1, 2]}'],
    ['{"a": "b}', 'string', '{"a": "b"}'],
    ['{"a": "b,\n"c": 1}', 'string', '{"a": "b",\n"c": 1}'],
    ['{"a": 01}', 'word', '{"a": "01"}'],
    ['{"a": 1,', 'unclosed', '{"a": 1}'],
    ['{"a": xin chào, "b": 1}', 'word', '{"a": "xin chào", "b": 1}'],
    [String.raw`{'a': 'it\'s "b"\n'}`, 'quote', String.raw`{"a": 'it\'s "b"\n'}`],
    [String.raw`['it\'s "b"\n']`, 'quote', String.raw`["it's \"b\"\n"]`],
    [String.raw`{"a": "C:\data\new"}`, 'escape', String.raw`{"a": "C:\\data\new"}`],
    ['{"a": "x\ty"}', 'escape', String.raw`{"a": "x\ty"}`],
  ])('points at the error in %j and can fix it', (text, why, want) => {
    expect(check(text)?.why).toBe(why);
    expect(fixed(text)).toBe(want);
  });

  it.each([
    ['{"a":}', 'value'],
    ['{"a":1]', 'wrong'],
    ['{} x', 'after'],
    ['{,}', 'name'],
    ['{"a":1}}', 'after'],
    ['{"a": ', 'unclosed'],
    ['{"a"', 'colon'],
    ['{"a": "xin" chào"}', 'comma'],
    ['{"a": https://a.test/b}', 'word'],
    ['[xin chào]', 'word'],
  ])('reports %j without guessing a fix', (text, why) => {
    expect(check(text)?.why).toBe(why);
    expect(fixed(text)).toBeNull();
  });

  it('does not report while the cursor is still where you are typing', () => {
    for (const [text, head] of [
      ['{"a": 1,}', 8],
      ['{"a": }', 6],
      ['{"a": tru}', 9],
    ] as const) {
      const wrong = check(text);
      expect(wrong && isUnfinished(text, head, wrong)).toBe(true);
      expect(wrong && isUnfinished(text, 0, wrong)).toBe(false);
    }
  });

  it('brackets nested tens of thousands deep are given up on, not crashed on', () => {
    expect(check('['.repeat(20_000))).toBeNull();
  });

  it('a 250 KB body is still checked at once', () => {
    const big = JSON.stringify(
      Array.from({ length: 6000 }, (_, id) => ({ id, name: `Sách số ${id}` })),
    );
    expect(big.length).toBeGreaterThan(200_000);
    const start = performance.now();
    expect(check(big)).toBeNull();
    expect(performance.now() - start).toBeLessThan(500);
  });
});
