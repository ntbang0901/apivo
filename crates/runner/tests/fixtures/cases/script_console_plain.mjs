// Printed values reach the reader with the right type and full content.
import { script } from '../helpers.mjs';

const one = (name, ...lines) => ({ name, collection: { item: [{ name: 'a', event: [script('test', ...lines)], request: '__BASE__/a' }] } });

export default [
  one('an object with message and stack is not an error', "console.log({ message: 'Not found', stack: 'at x', status: 404 });"),
  one('an object with a __proto__ key read from JSON', `console.log(JSON.parse('{"a":1,"__proto__":{"x":1}}'));`),
];
