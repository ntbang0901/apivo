export const script = (listen, ...exec) => ({ listen, script: { exec } });

/** Đổi body của một request trong phần kết quả, kèm Content-Length. */
export function setBody(request, body) {
  request.body = body;
  request.headers.find(([name]) => name === 'Content-Length')[1] = String(Buffer.byteLength(body));
}

/** Thân của một hàm, để viết script trong ca như code thường chứ không phải viết trong chuỗi. */
export const body = (code) => {
  const text = code.toString();
  return text.slice(text.indexOf('{') + 1, text.lastIndexOf('}'));
};

/** Ca có một request tên A với script viết bằng hàm. `reply` là câu trả lời cho nó, `after` là các request theo sau. */
export const run = (name, { pre, test, reply, request = '__BASE__/a', after = [], replies, ...rest }) => ({
  name,
  ...rest,
  replies: { ...(reply && { '/a': reply }), ...replies },
  collection: {
    item: [
      { name: 'A', event: [...(pre ? [script('prerequest', body(pre))] : []), ...(test ? [script('test', body(test))] : [])], request },
      ...after,
    ],
  },
});
