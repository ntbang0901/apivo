export const script = (listen, ...exec) => ({ listen, script: { exec } });

/** Changes one request body in the results, with its Content-Length. */
export function setBody(request, body) {
  request.body = body;
  request.headers.find(([name]) => name === 'Content-Length')[1] = String(Buffer.byteLength(body));
}

/** A function body, so case scripts are written as ordinary code rather than strings. */
export const body = (code) => {
  const text = code.toString();
  return text.slice(text.indexOf('{') + 1, text.lastIndexOf('}'));
};

/** A case with one request named A whose script is written as functions. `reply` answers it, `after` are following requests. */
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
