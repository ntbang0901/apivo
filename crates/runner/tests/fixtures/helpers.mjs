export const script = (listen, ...exec) => ({ listen, script: { exec } });

/** Đổi body của một request trong phần kết quả, kèm Content-Length. */
export function setBody(request, body) {
  request.body = body;
  request.headers.find(([name]) => name === 'Content-Length')[1] = String(Buffer.byteLength(body));
}
