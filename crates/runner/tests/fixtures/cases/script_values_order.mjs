// Values of every type put into variables and read in scripts, {{variables}} and later requests.
import { script } from '../helpers.mjs';

// One request per case; the script runs after the response unless stated.
const one = (name, exec, { reply, before, next, ...rest } = {}) => ({
  name,
  ...rest,
  ...(reply && { replies: { '/a': reply } }),
  collection: {
    ...(rest.variable && { variable: rest.variable }),
    item: [
      { name: 'A', event: [...(before ? [script('prerequest', ...[before].flat())] : []), ...(exec ? [script('test', ...[exec].flat())] : [])], request: '__BASE__/a' },
      ...(next ? [{ name: 'B', request: { method: 'POST', url: '__BASE__/b', body: { mode: 'raw', raw: next } } }] : []),
    ],
  },
});

export default [
  one('variable order after resetting', "pm.environment.set('b', 'mới'); pm.environment.unset('a'); pm.environment.set('a', 'cuối');", { environment: { a: 1, b: 2, c: 3 } }),
];
