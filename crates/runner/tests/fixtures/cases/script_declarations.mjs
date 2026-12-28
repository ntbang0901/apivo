// var, let, const, function, class declarations and overwriting built-in names only affect that script.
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
    'var, let, const, function and class declarations live only in that script; overwriting pm, console, _ too',
    { prerequest: ['var v = 1; let l = 1; const c = 1; function f() {} class K {}', "pm = 1; console = 2; _ = 3; tests = 4;"] },
    { test: "pm.test('script sau vẫn sạch', () => pm.expect([typeof v, typeof l, typeof c, typeof f, typeof K, typeof pm, typeof console, typeof _, typeof tests].join()).to.equal('undefined,undefined,undefined,undefined,undefined,object,object,function,object'));" },
  ),
];
