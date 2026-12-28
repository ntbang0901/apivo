// Variables declared with a type: the file holds text; what scripts and requests read.
import { script, setBody } from '../helpers.mjs';

const list = [
  { key: 'n', value: '007', type: 'number' },
  { key: 'b', value: 'false', type: 'boolean' },
  { key: 's', value: '1.50', type: 'string' },
  { key: 't', value: '1.50', type: 'text' },
  { key: 'k', value: 'x y', type: 'secret' },
  { key: 'd', value: 5, type: 'default' },
];
const show = "console.log(['n', 'b', 's', 't', 'k', 'd'].map((key) => pm.variables.get(key)));";
const collection = (more) => ({ ...more, item: [{ name: 'A', event: [script('prerequest', show)], request: { method: 'POST', url: '__BASE__/a', body: { mode: 'raw', raw: '{{n}}|{{b}}|{{s}}|{{t}}|{{k}}|{{d}}' } } }] });

/** Scripts read converted values as in the reference, while the request and variables after the run keep the file's text. */
const keepsText = (scope) => ({
  why: 'Postman turns 007 into 7 and the text false into true right in the request',
  ours: (expected) => {
    setBody(expected.requests[0], '007|false|1.50|1.50|x y|5');
    expected[scope][0].value = '007';
    expected[scope][1].value = 'false';
  },
});

export default [
  { name: 'trong environment', environment: list, collection: collection(), ...keepsText('environment') },
  { name: 'trong globals', globals: list, collection: collection(), ...keepsText('globals') },
  { name: 'trong collection', collection: collection({ variable: list }), ...keepsText('collection') },
];
