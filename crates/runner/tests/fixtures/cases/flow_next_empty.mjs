// setNextRequest: where it jumps, when it ends the iteration, and which value wins when several scripts set it.
import { script } from '../helpers.mjs';

const get = (name, ...event) => ({ name, event, request: { method: 'GET', url: `__BASE__/${encodeURIComponent(name)}` } });
const after = (...lines) => script('test', ...lines);
const next = (target) => `pm.execution.setNextRequest(${JSON.stringify(target)});`;

export default [
  {
    name: 'an empty string stops, even when a request has no name',
    collection: { item: [get('A', after(next(''))), get('B'), { ...get(''), request: '__BASE__/khong-ten' }] },
  },
];
