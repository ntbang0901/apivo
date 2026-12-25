// Những phần của JavaScript mà QuickJS dễ làm khác V8: ngày, số, chuỗi, regex, lỗi, thứ tự hẹn giờ. Ca nào theo giờ của
// máy thì không được in ra múi giờ hay mốc thời gian, để chạy ở đâu cũng ra một kết quả.
import { script } from '../helpers.mjs';
const one = (name, ...exec) => ({ name, collection: { item: [{ name: 'A', event: [script('test', ...exec)], request: '__BASE__/a' }] } });

export default [
  one('Date.parse: chữ có múi giờ hoặc chỉ có ngày', "for (const s of ['2024-01-15', '2024-01-15T10:30:00Z', '2024-01-15T10:30:00.123456Z', '2024-01-15T10:30:00.1234567Z', '2024-01-15T10:30:00.1Z', '2024-01-15T10:30:00+07:00', '2024-01-15T10:30:00+0700', '2024-01-15 10:30:00Z', '2024-01-15 10:30:00 +0700', 'Mon, 15 Jan 2024 10:30:00 GMT', 'Mon Jan 15 2024 10:30:00 GMT+0700 (Indochina Time)', '15 January 2024 10:30 UTC', '2024-01', '2024', '20240115T103000Z', '2024-01-15T24:00:00Z', '2024-02-30', '2024-13-01', '2024-01-15T10:30Z', 'Sat, 01 Jan 2000 00:00:00 +0000', '2000-01-01T00:00:00-0330', 'Thu, 01 Jan 1970 00:00:00 GMT+0200', '+002024-01-15T00:00:00Z', '2024-01-15T10:30:00 Z']) console.log(s, new Date(s).getTime());"),
  {
    ...one('Date.parse: múi giờ thiếu phút, chữ t và z viết thường', "for (const s of ['2024-01-15T10:30:00+07', '2024-01-15t10:30:00z']) console.log(s, new Date(s).getTime());"),
    why: 'Bộ đọc ngày của QuickJS nhận múi giờ thiếu phút mà không nhận chữ thường, ngược với V8',
    ours: ({ console }) => {
      console[0][2] = 1705289400000;
      console[1][2] = 'NaN';
    },
  },
  one('Date thành chữ theo giờ của máy', "const d = new Date(2024, 0, 15, 10, 30, 0, 123); const hide = (text) => text.replace(/GMT[+-]\\d{4} \\(.+\\)/, 'GMT (tên múi giờ)'); console.log(hide(d.toString()), hide(String(d)), hide(d + 1), hide(d.toTimeString())); console.log(d.toDateString(), d.getYear()); console.log(d.toLocaleString(), d.toLocaleDateString(), d.toLocaleTimeString());"),
  one('RegExp', "console.log('a-b_c'.replace(/(\\w)-(\\w)/, '$2$1$$$&$`'), 'aaa'.replace(/a/g, (m, i) => i), 'x'.match(/y/), 'abc'.search(/c/), 'a,b;c'.split(/[,;]/), 'a1b2'.split(/(\\d)/)); console.log(/(?<y>\\d{4})-(?<m>\\d\\d)/.exec('2024-05').groups.y, '2024-05'.replace(/(?<y>\\d{4})-(?<m>\\d\\d)/, '$<m>/$<y>'), /^\\p{L}+$/u.test('Nguyễn'), /\\bđi\\b/.test('ta đi đâu'), /a.c/s.test('a\\nc'), /^b/m.test('a\\nb')); const re = /a/g; re.test('aa'); console.log(re.lastIndex, re.flags, String(re), RegExp('/').source);"),
  {
    ...one('RegExp.$1 và các kết quả của lần khớp gần nhất', "/(\\d+)-(\\w+)/.test('12-ab'); console.log(RegExp.$1, RegExp.$2, RegExp['$&'], RegExp.lastMatch);"),
    why: 'QuickJS không có phần này; dùng kết quả của match hay exec thì chạy được ở cả hai',
    ours: ({ console }) => {
      console[0] = ['log', 'undefined', 'undefined', 'undefined', 'undefined'];
    },
  },
  one('Error', "const e = new Error('m', { cause: 1 }); console.log(e.message, e.name, String(e), e.cause, typeof e.stack, e.stack.split('\\n')[0], Object.keys(e), JSON.stringify(e)); console.log(typeof Error.captureStackTrace, typeof Error.stackTraceLimit); function My(m) { this.message = m; Error.captureStackTrace && Error.captureStackTrace(this, My); } My.prototype = Object.create(Error.prototype); My.prototype.name = 'My'; const x = new My('q'); console.log(x instanceof Error, String(x), typeof x.stack); try { null.f(); } catch (err) { console.log(err.name, err instanceof TypeError); }"),
  {
    ...one('Intl', "const at = new Date(Date.UTC(2024, 6, 5, 20, 4, 9)); console.log(new Intl.NumberFormat('en-US').format(1234567.891), new Intl.NumberFormat('en-US', { style: 'currency', currency: 'USD' }).format(12.5)); console.log(new Intl.DateTimeFormat('en-CA', { timeZone: 'Asia/Ho_Chi_Minh', year: 'numeric', month: '2-digit', day: '2-digit' }).format(at)); console.log(new Intl.DateTimeFormat('en-US', { timeZone: 'UTC', hour: '2-digit', minute: '2-digit', hour12: false }).formatToParts(at).map((p) => p.value).join(''));"),
    newman: 'Newman 6.2.3 không có Intl',
  },
  {
    ...one('Intl múi giờ của máy', "console.log(typeof Intl.DateTimeFormat().resolvedOptions().timeZone);"),
    newman: 'Newman 6.2.3 không có Intl',
  },
  one('toLocaleString với nhiều ngôn ngữ và tùy chọn', "const at = new Date(2024, 6, 6, 3, 4, 9); console.log(new Date(Date.UTC(2024, 6, 5, 20, 4, 9)).toLocaleString('sv', { timeZoneName: 'short', timeZone: 'UTC' })); console.log(at.toLocaleDateString('en-CA'), at.toLocaleTimeString('en-GB'), at.toLocaleTimeString('it-IT'), at.toLocaleDateString('fr-FR'), at.toLocaleDateString('ja-JP'), at.toLocaleDateString('vi-VN', { weekday: 'long', year: 'numeric', month: 'long', day: 'numeric' }), at.toLocaleString('en-US', { month: 'short' }), at.toLocaleString('en-US', { dateStyle: 'medium', timeStyle: 'short' }), at.toLocaleDateString(undefined, { dateStyle: 'full' }));"),
];
