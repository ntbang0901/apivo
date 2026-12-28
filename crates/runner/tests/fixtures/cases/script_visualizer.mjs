// pm.visualizer: which template, data and options reach each request's view.
import { script } from '../helpers.mjs';

const get = (name, ...codes) => ({ name, event: codes.map((code) => script('test', code)), request: `__BASE__/${name}` });
const one = (name, ...codes) => ({ name, collection: { item: [get('a', ...codes)] } });

export default [
  one('template, data, options', "pm.visualizer.set('<b>{{a}}</b>', { a: pm.response.code, b: [1, null, { c: 'ổ' }] }, { noEscape: true });"),
  one('template only', "pm.visualizer.set('<b>chữ</b>');"),
  one('called twice, the last call wins', "pm.visualizer.set('một', { a: 1 }); pm.visualizer.set('hai');"),
  one('a later script replaces the earlier script\'s view', "pm.visualizer.set('một', { a: 1 });", "pm.visualizer.set('hai', { b: 2 });"),
  one('a later script not calling it leaves the view as is', "pm.visualizer.set('một', { a: 1 });", '1;'),
  one('clear in the same script', "pm.visualizer.set('một', { a: 1 }); pm.visualizer.clear();"),
  one(
    'wrong argument types throw',
    "for (const args of [[], [1], ['x', 1], ['x', {}, 1]]) { try { pm.visualizer.set(...args); console.log('được'); } catch (error) { console.log(error.message); } }",
  ),
  {
    name: 'one view per request and iteration',
    iterations: 2,
    collection: { item: [get('a', "pm.visualizer.set('vòng {{i}}', { i: pm.info.iteration });"), get('b')] },
  },
];
