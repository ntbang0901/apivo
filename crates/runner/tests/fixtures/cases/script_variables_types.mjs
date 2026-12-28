// Typed variables: converted when read in scripts, stored depending on scope.
import { script } from '../helpers.mjs';

const types = ['string', 'number', 'boolean', 'array', 'object', 'any', 'json'];
const given = { null: 'null', undefined: 'undefined', number: '7', 'the text false': "'false'", 'the text abc': "'abc'", 'the text 0': "'0'", object: '{ a: 1 }', 'the text JSON': "'[1]'" };
const show = (scope, key) => `(() => { const value = ${scope}.get(${key}); return [typeof value, String(value), JSON.stringify(value)].join(' '); })()`;

export default [
  ...Object.entries(given).map(([name, value]) => ({
    name: `a typed collection variable set to ${name}`,
    collection: {
      variable: types.map((type) => ({ key: type, value: type === 'object' ? '{"b":2}' : '1', type })),
      item: [
        {
          name: 'a',
          event: [
            script('prerequest', `for (const type of ${JSON.stringify(types)}) { pm.collectionVariables.set(type, ${value}); pm.environment.set(type, ${value}, type); console.log(type, ${show('pm.collectionVariables', 'type')}, ${show('pm.environment', 'type')}); }`),
            script('test', `for (const type of ${JSON.stringify(types)}) console.log(type, ${show('pm.collectionVariables', 'type')}, ${show('pm.environment', 'type')});`),
          ],
          request: '__BASE__/a',
        },
      ],
    },
  })),
  {
    name: 'variables declared with a type',
    collection: {
      variable: [
        { key: 'json', type: 'json', value: '{"a":1}' },
        { key: 'json hỏng', type: 'json', value: 'không phải' },
        { key: 'array', type: 'array', value: 'abc' },
      ],
      item: [{ name: 'a', event: [script('prerequest', "for (const variable of pm.collectionVariables.values.members) console.log(variable.key, variable.type, typeof variable.get(), JSON.stringify(variable.get()));")], request: '__BASE__/a' }],
    },
  },
  {
    name: 'a typed set only changes the type read in scripts; the original value is stored',
    collection: {
      item: [{
        name: 'A',
        event: [script('prerequest', "pm.environment.set('n', '5', 'number'); pm.environment.set('b', 'false', 'boolean'); console.log(pm.environment.get('n'), pm.environment.get('b'));")],
        request: { method: 'POST', url: '__BASE__/a', body: { mode: 'raw', raw: '{{n}} {{b}}' } },
      }],
    },
  },
  {
    name: 'an object set then edited is saved in its final form; edited after get without set it is not saved',
    environment: [{ key: 'kept', value: { y: 1 }, type: 'any' }],
    collection: {
      item: [
        { name: 'a', event: [script('prerequest', "const mine = { n: 1 }; pm.environment.set('mine', mine); mine.n = 2; pm.environment.get('kept').x = 1; pm.environment.set('other', 1);")], request: '__BASE__/a' },
        { name: 'b', event: [script('prerequest', "console.log(JSON.stringify(pm.environment.get('mine')), JSON.stringify(pm.environment.get('kept')));")], request: '__BASE__/b' },
      ],
    },
  },
];
