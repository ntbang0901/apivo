import { describe, expect, it } from 'vitest';
import { check, isUnfinished } from './check';

const fixed = (text: string) => {
  const fix = check(text)?.fix;
  return fix ? text.slice(0, fix.from) + fix.insert + text.slice(fix.to) : null;
};

describe('kiểm JSON đang gõ', () => {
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
  ])('nhận %j', (text) => {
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
  ])('chỉ đúng chỗ sai của %j và sửa hộ được', (text, why, want) => {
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
  ])('báo %j mà không đoán cách sửa', (text, why) => {
    expect(check(text)?.why).toBe(why);
    expect(fixed(text)).toBeNull();
  });

  it('chưa báo khi con trỏ còn đứng ở chỗ đang gõ', () => {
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

  it('ngoặc lồng hàng vạn cấp thì thôi, không sập', () => {
    expect(check('['.repeat(20_000))).toBeNull();
  });

  it('body 250 KB vẫn kiểm xong ngay', () => {
    const big = JSON.stringify(
      Array.from({ length: 6000 }, (_, id) => ({ id, name: `Sách số ${id}` })),
    );
    expect(big.length).toBeGreaterThan(200_000);
    const start = performance.now();
    expect(check(big)).toBeNull();
    expect(performance.now() - start).toBeLessThan(500);
  });
});
