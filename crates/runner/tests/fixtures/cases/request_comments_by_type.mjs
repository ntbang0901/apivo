// Collection cũ không có ô language, nên Postman nhìn Content-Type gõ tay để biết body có phải JSON không.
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
    name: 'chưa chọn language nhưng gõ Content-Type JSON thì vẫn bỏ chú thích',
    collection: { item: [post('application/json'), post('application/json; charset=utf-8'), post('application/vnd.api+json'), post('application/problem+json; x=1')] },
  },
  {
    name: 'Content-Type viết khác thường, bị tắt, hoặc đã chọn language khác',
    collection: { item: [post('APPLICATION/JSON'), post(' application/json'), post('application/json5'), post('application/a; b=+json'), post('application/json', { disabled: true }), post('application/json', {}, 'text')] },
  },
];
