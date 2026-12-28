// What the sandbox offers in a real run: JavaScript functions, modules, libraries loaded from variables.
import { script } from '../helpers.mjs';

const one = (name, code, extra = {}) => ({
  name,
  collection: { item: [{ name: 'a', event: [script('test', ...code)], request: '__BASE__/a' }] },
  ...extra,
});
/** Logs each expression's value; a failing one logs the error name and carries on. */
const probe = (...expressions) =>
  expressions.map((code) => {
    const label = JSON.stringify(code);
    return `try { console.log(${label}, ${code}); } catch (error) { console.log(${label}, 'lỗi', error.name); }`;
  });
const extras = ["typeof require('node:util').inspect", "require('node:path').join('a', 'b')", 'typeof new FormData().append', 'typeof performance.now()', "require('crypto-js/sha256')('a').toString().length"];

export default [
  one('libraries stored in variables, loaded with eval or new Function', [
    "pm.globals.set('lib', '(function (root, factory) { if (typeof module === \"object\" && module.exports) module.exports = factory(); else root.Lib = factory(); })(this, function () { return { add: function (a, b) { return a + b; } }; });');",
    "pm.globals.set('helper', '(function () { return { double: function (n) { return n * 2; } }; })()');",
    "pm.globals.set('body', 'function plusOne(n) { return n + 1; }');",
    "const helper = eval(pm.globals.get('helper')); console.log(helper.double(4));",
    "eval(pm.globals.get('body')); console.log(plusOne(1));",
    "console.log(new Function('n', 'return n * 3')(3));",
    "eval(pm.globals.get('lib')); console.log(this.Lib.add(1, 2));",
  ]),
  {
    ...one('btoa and atob', probe("btoa('abc')", "btoa('é')", "btoa('ấ')", "atob('YWJj')", "atob('YWI')", "atob('YW Jj')", "atob('a')", "atob('ab$c')", "atob('YQ=')", "atob('YQ==')", "atob('YWJj=')", "atob('=')", "atob('Y=Q=')")),
    newman: 'Newman 6.2.3 btoa silently loses data',
  },
  one('node: prefixed modules, FormData, performance and parts of crypto-js', probe(...extras), {
    ours: (expected) => {
      expected.console = ['function', 'a/b', 'function', 'number', 64].map((value, at) => ['log', extras[at], value]);
    },
    why: 'Postman lacks these; s1post has them so scripts written for Node just run',
  }),
  one(
    'pm.sendRequest with a url holding only raw',
    ["pm.sendRequest({ url: { raw: '__BASE__/raw?x=1' }, method: 'GET' }, (error, response) => console.log(error ? 'lỗi' : response.code));"],
    {
      ours: (expected) => {
        expected.requests.push({ ...expected.requests[0], line: 'GET /raw?x=1 HTTP/1.1' });
        expected.console = [['log', 200]];
      },
      why: 'Postman reports an empty url and does not send; s1post reads raw as when opening a collection',
    },
  ),
];
