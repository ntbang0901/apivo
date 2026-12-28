// Parts of JavaScript where QuickJS easily differs from V8: dates, numbers, strings, regex, errors, timer order. Machine-time
// cases must not print time zones or instants, so they give one result anywhere.
import { script } from '../helpers.mjs';
const one = (name, ...exec) => ({ name, collection: { item: [{ name: 'A', event: [script('test', ...exec)], request: '__BASE__/a' }] } });

export default [
  one('Date.parse: text without time zone uses the machine\'s time', "for (const s of ['2024-01-15T10:30:00', '2024-01-15 10:30', '2024-01-15 10:30:00', '2024-01-15 10:30:00.123', '2024/01/15', '2024/1/5 7:08', '12/25/2023', '12/25/2023 5:30 PM', '12/25/2023, 5:30:15 PM', '25/12/2023', '1/2/2024', 'Mon Jan 15 2024', 'Jan 15, 2024', 'January 15, 2024 10:30:00', '15 Jan 2024', '20240115', '2024-1-5', '', 'abc', 'today', 'T10:30', '10:30', '1700000000000', 'Jan 2024', '3 pm Jan 5 2024']) { const d = new Date(s); console.log(s, d.getFullYear(), d.getMonth() + 1, d.getDate(), d.getHours(), d.getMinutes(), d.getSeconds(), d.getMilliseconds()); }"),
  {
    ...one('Date to text in UTC, invalid date', "const d = new Date(1705289400123); console.log(d.toUTCString(), d.toGMTString()); console.log(d.toISOString(), d.toJSON()); console.log(String(new Date(NaN)), new Date(NaN).toJSON()); try { new Date(NaN).toISOString(); } catch (e) { console.log(e.name, e.message); }"),
    why: 'JavaScript error messages are QuickJS\'s',
    ours: ({ console }) => {
      console[3][2] = 'Date value is NaN';
    },
  },
  one('Date with arguments', "const show = (d) => console.log(d.getFullYear(), d.getMonth() + 1, d.getDate(), d.getHours(), d.getMinutes()); show(new Date(2024, 0, 31, 25, 61)); show(new Date(2024, 0)); show(new Date(99, 0)); show(new Date('2024', '0', '5')); show(new Date('5')); console.log(Date.UTC(2024, 1, 29), new Date(null).getTime(), new Date(undefined).getTime(), new Date(true).getTime()); const d = new Date(2024, 0, 31); d.setMonth(1); show(d); d.setDate(0); show(d); d.setHours(0, 0, 0, 0); show(d); console.log(new Date(d).getTime() === d.getTime());"),
  one('numbers to text', "console.log((1.005).toFixed(2), (0.5).toFixed(0), (1.5).toFixed(0), (2.5).toFixed(0), (-1.5).toFixed(0), (1e21).toFixed(2), (0.000001234).toString(), (1234.5678).toExponential(2), (0.1 + 0.2), (123.456).toPrecision(4), (255).toString(16), (0.1).toString(3).slice(0, 20), (1e21) + '', (1.10) + '', 5e-324, 1.7976931348623157e308, (25).toString(36), (-7.5).toString(2)); console.log(parseInt('08'), parseInt('0x1f'), parseInt('12px'), parseFloat('1.5e3abc'), Number(''), Number(' 12 '), Number('1_000'), Number('0b11'), +[], +{}, +'1,000', Math.round(-0.5), Math.round(2.5), Math.max(), Math.min());"),
  one('sorting and arrays', "console.log([10, 9, 1, 2].sort(), [3, 1, 2].sort((a, b) => b - a), ['b', undefined, 'a', 'c'].sort(), [1, 2, 3, 4, 5].copyWithin(0, 3), Array.from('đá'), [...'ab'].length, [,1].length, [1, [2, [3, [4]]]].flat(2), Array(3).fill().map((_, i) => i), [1, 2, 3].includes(NaN), [NaN].includes(NaN), [NaN].indexOf(NaN)); const people = [{ n: 'b', a: 1 }, { n: 'a', a: 1 }, { n: 'c', a: 0 }]; console.log(people.sort((x, y) => x.a - y.a).map((p) => p.n)); console.log([5, 25, 100].sort().join(), ['B', 'a', 'C'].sort(), [true, false].sort(), [1, 2, 3].findLast((x) => x < 3), typeof Object.groupBy, typeof [].toSorted);"),
  one('strings', "console.log('abc'.substr(-2, 1), 'abc'.substring(2, 0), 'abc'.slice(-2), 'a-b-c'.split('-', 2), ' x '.trim() + '|', 'x'.padEnd(3, 'ab') + '|', 'aXbX'.lastIndexOf('X'), 'abc'.charAt(9) === '', 'abc'[9], 'ß'.toUpperCase(), 'I'.toLowerCase(), 'ĐẶNG'.toLowerCase(), 'đặng'.toUpperCase(), 'a\\u0323'.normalize() , 'z'.codePointAt(), String.fromCodePoint(128512), '🎉'.length, encodeURIComponent('a b&c=đ/?\\'()*!~'), encodeURI('http://x/đ ?a=b c#h'), escape('đ a+b'), unescape('%u0111%20'), decodeURIComponent('%C4%91')); console.log('%s', 'x', 'abc'.anchor('q'), 'abc'.bold(), 'abc'.at(-1), 'abc'.localeCompare('abd'), 'a\\tb'.length, 'x'.concat(1, null));"),
  one('JSON', "console.log(JSON.stringify({ a: undefined, b: () => 1, c: Symbol('x'), d: null, e: NaN, f: new Date(0), g: [undefined, () => 1], h: Infinity, i: 'đ\\u2028\\n\"', j: new Map([[1, 2]]), k: Object(1n) instanceof Object })); console.log(JSON.stringify({ b: 1, a: [1, { c: 2 }] }, null, 2)); console.log(JSON.stringify({ b: 1, a: 2 }, ['a']), JSON.stringify([1, 2], null, '--'), JSON.stringify('x'), JSON.stringify(undefined), JSON.stringify({ toJSON: () => 5 })); console.log(JSON.stringify({ 2: 'b', 1: 'a', z: 1, y: 2 }), JSON.parse('{\"1\":1,\"b\":2,\"0\":3}'), JSON.parse(' [1 , 2 ] '), JSON.parse('\"\\\\u0111\"'), JSON.parse('1e400'), JSON.parse('123456789012345678901234567890')); try { JSON.parse('{a:1}'); } catch (e) { console.log(e.name); } console.log(JSON.stringify({ a: 1.0, b: 1e21, c: 1e-7, d: -0 }), JSON.stringify('\\ud800'));"),
  {
    ...one('decodeURIComponent on broken text', "try { decodeURIComponent('%'); } catch (e) { console.log(e.name, e.message); }"),
    why: 'JavaScript error messages are QuickJS\'s',
    ours: ({ console }) => {
      console[0][2] = 'expecting hex digit';
    },
  },
  one('objects', "const o = { b: 1, a: 2, 1: 'x', [Symbol('s')]: 3, get g() { return 4; } }; console.log(Object.keys(o), Object.entries(o), Object.assign({}, o, null, { c: 1 }), { ...o, a: 9 }, Object.getOwnPropertyNames('ab')); const f = Object.freeze({ a: { b: 1 } }); f.a.b = 2; f.c = 1; console.log(f); console.log(typeof null, typeof undefined, typeof NaN, void 0, null ?? 1, 0 || 2, 0 ?? 2, [] + {}, [] == false, null == undefined, '1' == 1, NaN === NaN, Object.is(-0, 0)); var hoisted = typeof later; var later = 1; console.log(hoisted, delete o.b, 'b' in o, o.hasOwnProperty('a')); label: { break label; } switch (3) { case 1: default: console.log('mặc định'); }"),
  one('toLocaleString as commonly used to convert time zones', "const at = new Date(Date.UTC(2024, 6, 5, 20, 4, 9)); console.log(new Date(at.toLocaleString('en-US', { timeZone: 'Asia/Ho_Chi_Minh' })).getHours()); console.log(at.toLocaleString('sv-SE', { timeZone: 'Asia/Ho_Chi_Minh' }));"),
  {
    ...one('timers', "const order = []; setTimeout(() => order.push('t0'), 0); setTimeout(() => order.push('t10'), 10); setImmediate(() => order.push('im')); Promise.resolve().then(() => order.push('p')); queueMicrotask(() => order.push('mt')); order.push('sync'); setTimeout(() => console.log(order.join(' ')), 40); const h = setTimeout(() => order.push('không'), 5); clearTimeout(h); console.log(typeof h);"),
    newman: 'Newman 6.2.3 has no queueMicrotask',
  },
  {
    ...one('extra setTimeout arguments', "setTimeout((a, b) => console.log(a, b), 1, 'x', 'y');"),
    why: 'Postman drops these arguments; browsers and Node pass them to the function',
    ours: (expected) => {
      expected.console = [['log', 'x', 'y']];
    },
  },
  one('nested timers and async', "(async () => { for (const n of [1, 2, 3]) { await new Promise((r) => setTimeout(r, 5)); console.log('bước', n); } })(); console.log('ngay'); const sleep = (ms) => new Promise((r) => setTimeout(r, ms)); sleep(30).then(() => pm.test('sau khi ngủ', () => { pm.expect(1).to.equal(1); }));"),
  one('blocking with a while loop', "const end = Date.now() + 100; while (Date.now() < end); console.log('xong'); pm.test('vẫn chạy', () => {});"),
];
