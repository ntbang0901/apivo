// Old collections have no language field, so the reference reads the typed Content-Type to tell whether the body is JSON.
const post = (type) => ({ name: type, request: { method: 'POST', url: '__BASE__/a', header: [{ key: 'Content-Type', value: type }], body: { mode: 'raw', raw: '{\n  // ghi chú\n  "a": 1 /* c */\n}' } } });

export default [
  {
    name: 'no language chosen and a non-JSON Content-Type keeps comments',
    collection: { item: [post('text/json'), post('text/plain'), post('application/x-json'), post('application/xml')] },
  },
];
