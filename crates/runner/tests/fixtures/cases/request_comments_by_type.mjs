// Old collections have no language field, so the reference reads the typed Content-Type to tell whether the body is JSON.
const post = (type, more, language) => ({
  name: type,
  request: {
    method: 'POST',
    url: '__BASE__/a',
    header: [{ key: 'content-type', value: type, ...more }],
    body: { mode: 'raw', raw: '{\n  // ghi chú\n  "a": 1 /* c */\n}', ...(language && { options: { raw: { language } } }) },
  },
});

export default [
  {
    name: 'no language chosen but a typed JSON Content-Type still strips comments',
    collection: { item: [post('application/json'), post('application/json; charset=utf-8'), post('application/vnd.api+json'), post('application/problem+json; x=1')] },
  },
  {
    name: 'Content-Type spelled oddly, disabled, or another language chosen',
    collection: { item: [post('APPLICATION/JSON'), post(' application/json'), post('application/json5'), post('application/a; b=+json'), post('application/json', { disabled: true }), post('application/json', {}, 'text')] },
  },
];
