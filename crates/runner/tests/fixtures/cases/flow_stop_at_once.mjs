// stopOnFailure (`--bail failure` on the reference's command line): what counts as failed, where it stops at once, what still finishes.
import { script } from '../helpers.mjs';

const get = (name, ...event) => ({ name, event, request: { method: 'GET', url: `__BASE__/${encodeURIComponent(name)}` } });
const before = (...lines) => script('prerequest', ...lines);
const after = (...lines) => script('test', ...lines);
const folder = (name, item, ...event) => ({ name, item, event });
const fail = "pm.test('hỏng', () => pm.expect(1).to.equal(2));";
const log = (text) => `console.log('${text}');`;
const stop = { stopOnFailure: true };
const broken = 'http://127.0.0.1:1/';

export default [
  {
    ...stop,
    name: 'a failed test in the collection script stops folder and request scripts',
    collection: {
      event: [after(fail, log('collection')), after(log('collection, script thứ hai'))],
      item: [folder('F', [get('A', after(log('A')))], after(log('F'))), get('B')],
    },
  },
  {
    ...stop,
    name: 'a failed test in the pre-request script means no send',
    collection: { event: [before(fail, log('collection'))], item: [get('A', before(log('A')), after(log('sau'))), get('B')] },
  },
  {
    ...stop,
    name: 'a failing pre-request script means no send',
    collection: { item: [get('A', before(log('A'), 'không_có();'), after(log('sau'))), get('B')] },
  },
  {
    ...stop,
    name: 'a failing post-response script stops the scripts below it',
    collection: { event: [after('không_có();')], item: [get('A', after(log('A'))), get('B')] },
  },
  {
    ...stop,
    name: 'an unsendable request stops the run',
    collection: { event: [after(log('collection'))], item: [{ ...get('A', after(log('A'))), request: broken }, get('B')] },
  },
];
