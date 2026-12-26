// Collection cũ không có ô language, nên Postman nhìn Content-Type gõ tay để biết body có phải JSON không.
const post = (type) => ({ name: type, request: { method: 'POST', url: '__BASE__/a', header: [{ key: 'Content-Type', value: type }], body: { mode: 'raw', raw: '{\n  // ghi chú\n  "a": 1 /* c */\n}' } } });

export default [
  {
    name: 'chưa chọn language, Content-Type không phải JSON thì giữ chú thích',
    collection: { item: [post('text/json'), post('text/plain'), post('application/x-json'), post('application/xml')] },
  },
];
