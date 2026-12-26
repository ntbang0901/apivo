// Những gì có sẵn trong sandbox khi chạy thật: hàm của JavaScript, module, thư viện nạp từ biến.
import { script } from '../helpers.mjs';

const one = (name, code, extra = {}) => ({
  name,
  collection: { item: [{ name: 'a', event: [script('test', ...code)], request: '__BASE__/a' }] },
  ...extra,
});
/** Ghi giá trị của từng biểu thức; biểu thức nào bị lỗi thì ghi tên lỗi và chạy tiếp. */
const probe = (...expressions) =>
  expressions.map((code) => {
    const label = JSON.stringify(code);
    return `try { console.log(${label}, ${code}); } catch (error) { console.log(${label}, 'lỗi', error.name); }`;
  });
const extras = ["typeof require('node:util').inspect", "require('node:path').join('a', 'b')", 'typeof new FormData().append', 'typeof performance.now()', "require('crypto-js/sha256')('a').toString().length"];

export default [
  one('thư viện cất trong biến, nạp bằng eval hoặc new Function', [
    "pm.globals.set('lib', '(function (root, factory) { if (typeof module === \"object\" && module.exports) module.exports = factory(); else root.Lib = factory(); })(this, function () { return { add: function (a, b) { return a + b; } }; });');",
    "pm.globals.set('helper', '(function () { return { double: function (n) { return n * 2; } }; })()');",
    "pm.globals.set('body', 'function plusOne(n) { return n + 1; }');",
    "const helper = eval(pm.globals.get('helper')); console.log(helper.double(4));",
    "eval(pm.globals.get('body')); console.log(plusOne(1));",
    "console.log(new Function('n', 'return n * 3')(3));",
    "eval(pm.globals.get('lib')); console.log(this.Lib.add(1, 2));",
  ]),
  {
    ...one('btoa và atob', probe("btoa('abc')", "btoa('é')", "btoa('ấ')", "atob('YWJj')", "atob('YWI')", "atob('YW Jj')", "atob('a')", "atob('ab$c')", "atob('YQ=')", "atob('YQ==')", "atob('YWJj=')", "atob('=')", "atob('Y=Q=')")),
    newman: 'btoa của Newman 6.2.3 làm mất dữ liệu mà không báo',
  },
  one('module có tiền tố node:, FormData, performance và từng phần của crypto-js', probe(...extras), {
    ours: (expected) => {
      expected.console = ['function', 'a/b', 'function', 'number', 64].map((value, at) => ['log', extras[at], value]);
    },
    why: 'Postman không có những thứ này; s1post có để script viết cho Node chạy được luôn',
  }),
  one(
    'pm.sendRequest với url chỉ có raw',
    ["pm.sendRequest({ url: { raw: '__BASE__/raw?x=1' }, method: 'GET' }, (error, response) => console.log(error ? 'lỗi' : response.code));"],
    {
      ours: (expected) => {
        expected.requests.push({ ...expected.requests[0], line: 'GET /raw?x=1 HTTP/1.1' });
        expected.console = [['log', 200]];
      },
      why: 'Postman báo url rỗng và không gửi; s1post đọc luôn raw như khi mở collection',
    },
  ),
];
