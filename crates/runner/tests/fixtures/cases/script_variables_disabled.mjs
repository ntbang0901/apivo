// Unchecked variables, and variable order after scripts delete and set them again.
import { script } from '../helpers.mjs';

const values = [
  { key: 'on', value: '1' },
  { key: 'off', value: '2', disabled: true },
  { key: 'both', value: 'd1', disabled: true },
  { key: 'both', value: 'd2' },
  { key: 'last', value: '3' },
];
const each = (code) => `for (const [name, scope] of [['env', pm.environment], ['globals', pm.globals], ['collection', pm.collectionVariables]]) { ${code} }`;
const show = 'console.log(name, JSON.stringify(scope.toObject()));';
const change = (name, code) => ({
  name,
  environment: values,
  globals: values,
  collection: {
    variable: values,
    item: [
      { name: 'a', event: [script('prerequest', each(`${code} ${show}`))], request: '__BASE__/a?{{on}}|{{off}}|{{both}}|{{last}}|{{new}}' },
      { name: 'b', event: [script('prerequest', each(show))], request: '__BASE__/b?{{on}}|{{off}}|{{both}}|{{last}}|{{new}}' },
    ],
  },
});

export default [
  change('unset only removes enabled variables', "scope.unset('off'); scope.unset('both'); scope.unset('on');"),
  change('clear keeps disabled variables', 'scope.clear();'),
  change('clear then set again', "scope.clear(); scope.set('new', 'n'); scope.set('on', 'again');"),
  change('setting a disabled variable adds a new one', "scope.set('off', 'new'); scope.set('both', 'new');"),
  change('delete and set again with a new variable in between', "scope.unset('on'); scope.set('new', 1); scope.set('on', 9);"),
];
