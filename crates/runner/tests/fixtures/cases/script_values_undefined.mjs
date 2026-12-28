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
  one('set undefined then use it in the next request', "pm.environment.set('x', undefined); console.log(pm.environment.get('x'), pm.environment.has('x'), pm.variables.replaceIn('[{{x}}]'), typeof pm.environment.toObject().x);", { next: '[{{x}}]' }),
];
