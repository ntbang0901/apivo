// All scripts of a run share one JavaScript environment: undeclared variables, prototype additions and
// library state survive into later scripts. Many collections rely on this to write shared functions once.
import { script } from '../helpers.mjs';

const get = (name, events, path = name) => ({
  name,
  event: Object.entries(events).map(([listen, code]) => script(listen, ...[code].flat())),
  request: `__BASE__/${path}`,
});
/** Two identical requests, run after the collection scripts. */
const twice = (name, shared, events, path = '') => ({
  name,
  collection: {
    event: Object.entries(shared).map(([listen, code]) => script(listen, ...[code].flat())),
    item: ['a', 'b'].map((item) => get(item, events, item + path)),
  },
});

export default [
  twice(
    'shared functions assigned without declaration in the collection script',
    {
      prerequest: "helpers = { token: (name) => 'tk-' + name };",
      test: "utils = { checkStatus: (code) => pm.test('mã ' + code, () => pm.response.to.have.status(code)) };",
    },
    { prerequest: "pm.variables.set('token', helpers.token(pm.info.requestName));", test: 'utils.checkStatus(200);' },
    '?t={{token}}',
  ),
  twice(
    'shared functions take pm as an argument',
    { prerequest: "checkStatus = (pm, code) => pm.test('mã ' + code, () => pm.response.to.have.status(code));" },
    { test: 'checkStatus(pm, 200);' },
  ),
  twice(
    'shared functions keep the pm of the script that defined them',
    { prerequest: "whoAmI = () => [pm.info.eventName, pm.info.requestName, typeof pm.response];" },
    { test: "pm.test('pm cũ', () => pm.expect(whoAmI()).to.eql(['prerequest', pm.info.requestName, 'undefined']));" },
  ),
  twice(
    'functions added to array and string prototypes, and to lodash',
    { prerequest: ['Array.prototype.lastItem = function () { return this[this.length - 1]; };', "String.prototype.shout = function () { return this.toUpperCase() + '!'; };", '_.mixin({ double: (n) => n * 2 });'] },
    { test: "pm.test('dùng được', () => pm.expect([[1, 2].lastItem(), 'a'.shout(), _.double(4)]).to.eql([2, 'A!', 8]));" },
  ),
  twice(
    'functions added to Object.prototype, called through lodash',
    { prerequest: "Object.prototype.greet = function (name) { return 'xin chào ' + name; };" },
    { test: ["pm.test('gọi được', () => pm.expect(_.greet('An')).to.equal('xin chào An'));", "pm.test('phần còn lại vẫn chạy', () => { pm.response.to.have.status(200); pm.expect(pm.response.json().method).to.equal('GET'); });"] },
  ),
  twice(
    'schemas added to tv4 and functions added to chai',
    { prerequest: ["tv4.addSchema('number', { type: 'number' });", "require('chai').use((chai) => chai.Assertion.addMethod('even', function () { this.assert(this._obj % 2 === 0, 'phải chẵn', 'phải lẻ'); }));"] },
    { test: ["pm.test('tv4', () => pm.expect(tv4.validate('x', { $ref: 'number' })).to.equal(false));", "pm.test('chai', () => pm.expect(4).to.be.even());"] },
  ),
  {
    name: 'undeclared variables live across later requests and iterations',
    iterations: 2,
    collection: {
      item: [
        get('a', { prerequest: "count = typeof count === 'undefined' ? 1 : count + 1; pm.variables.set('count', count);" }, 'a?c={{count}}'),
        get('b', { prerequest: "pm.variables.set('count', typeof count === 'undefined' ? 'mất' : ++count);" }, 'b?c={{count}}'),
      ],
    },
  },
  {
    name: 'get a token once and keep it in a shared object',
    replies: { '/token': { headers: [['Content-Type', 'application/json']], body: { token: 'abc' } } },
    collection: {
      event: [
        script(
          'prerequest',
          "if (typeof cache === 'undefined') { cache = {}; pm.sendRequest('__BASE__/token', (error, response) => { cache.token = response.json().token; pm.variables.set('token', cache.token); }); }",
          "else pm.variables.set('token', cache.token + '-2');",
        ),
      ],
      item: ['a', 'b'].map((name) => get(name, {}, name + '?t={{token}}')),
    },
  },
  {
    name: 'a library modified by an earlier script',
    collection: {
      event: [script('prerequest', "_.mixin({ hi: () => 'mixin' }); require('moment').locale('vi'); CryptoJS.mine = 1; pm.mine = 1; tests.mine = true; Math.mine = 1; setTimeout.mine = 1; console.mine = 1; require('lodash').mine = 1;")],
      item: [{ name: 'A', event: [script('test', "console.log(typeof _.hi, require('moment').locale(), typeof CryptoJS.mine, typeof pm.mine, typeof tests.mine, typeof Math.mine, typeof setTimeout.mine, typeof console.mine, typeof require('lodash').mine);")], request: '__BASE__/a' }],
    },
  },
  {
    name: 'timers and Promises of an earlier script do not continue in a later one',
    collection: {
      item: [
        { name: 'A', event: [script('prerequest', "later = 0; setTimeout(() => { later += 1; }, 5);"), script('test', "console.log(typeof later === 'undefined' ? 'không có' : later);")], request: '__BASE__/a' },
        { name: 'B', event: [script('test', "console.log(typeof later === 'undefined' ? 'không có' : later);")], request: '__BASE__/b' },
      ],
    },
  },
];
