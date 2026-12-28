// A server recording requests and replying exactly like the testkit crate, so both sides receive the same.
import { createServer } from 'node:net';

const REASONS = { 200: 'OK', 201: 'Created', 204: 'No Content', 301: 'Moved Permanently', 302: 'Found', 303: 'See Other', 307: 'Temporary Redirect', 308: 'Permanent Redirect', 400: 'Bad Request', 401: 'Unauthorized', 404: 'Not Found', 500: 'Internal Server Error' };

/**
 * Opens a server for one case. `real` replaces "__BASE__" with the server address everywhere in a JSON value.
 *
 * A port equal to a number written in the case is swapped, since the results could not tell them apart.
 */
export async function startServer(test) {
  const written = JSON.stringify(test);
  for (;;) {
    const opened = await open(test.replies ?? {});
    if (!written.includes(opened.port)) return opened;
    opened.server.close();
  }
}

function open(given) {
  let replies;
  const real = (value) => JSON.parse(JSON.stringify(value).replaceAll('__BASE__', `http://127.0.0.1:${server.address().port}`));
  const requests = [];
  const served = {};
  const server = createServer((socket) => {
    let waiting = Buffer.alloc(0);
    socket.on('error', () => {});
    socket.on('data', (chunk) => {
      waiting = Buffer.concat([waiting, chunk]);
      for (let found = parse(waiting); found; found = parse(waiting)) {
        waiting = waiting.subarray(found.size);
        requests.push(found.request);
        answer(socket, found.request);
      }
    });
  });

  function answer(socket, request) {
    const [method, target] = request.line.split(' ');
    const key = [target, target.split('?')[0]].find((path) => Object.hasOwn(replies, path));
    const list = [replies[key] ?? echo(method, target, request)].flat();
    const turn = served[key] ?? 0;
    served[key] = turn + 1;
    const reply = list[Math.min(turn, list.length - 1)];
    const status = reply.status ?? 200;
    const body = Buffer.from(reply.bodyBase64 ?? asText(reply.body), reply.bodyBase64 ? 'base64' : 'utf8');
    const headers = [...(reply.headers ?? []), ['Content-Length', body.length]];
    const head = [`HTTP/1.1 ${status} ${reply.reason ?? REASONS[status] ?? ''}`, ...headers.map(([name, value]) => `${name}: ${value}`), '', ''];
    setTimeout(() => {
      socket.write(Buffer.concat([Buffer.from(head.join('\r\n')), method === 'HEAD' ? Buffer.alloc(0) : body]));
      if (reply.close) socket.end();
    }, reply.delay ?? 0);
  }

  return new Promise((resolve) => {
    server.listen(0, '127.0.0.1', () => {
      replies = real(given);
      resolve({ server, requests, real, port: String(server.address().port) });
    });
  });
}

function echo(method, target, { headers, body }) {
  return { headers: [['Content-Type', 'application/json']], body: { method, target, headers, body: body.toString() } };
}

const asText = (body) => (typeof body === 'object' ? JSON.stringify(body) : (body ?? ''));

function parse(bytes) {
  const end = bytes.indexOf('\r\n\r\n');
  if (end < 0) return undefined;
  const [line, ...rest] = bytes.subarray(0, end).toString().split('\r\n');
  const headers = rest.map((text) => [text.slice(0, text.indexOf(':')), text.slice(text.indexOf(':') + 1).trim()]);
  const value = (name) => headers.find(([key]) => key.toLowerCase() === name)?.[1] ?? '';
  const start = end + 4;
  if (/chunked/i.test(value('transfer-encoding'))) return parseChunks(bytes, start, { line, headers });
  // Case writers can type a wrong Content-Length; treat it as no body, like testkit.
  const size = start + (/^\d+$/.test(value('content-length')) ? Number(value('content-length')) : 0);
  return bytes.length < size ? undefined : { size, request: { line, headers, body: bytes.subarray(start, size) } };
}

function parseChunks(bytes, start, request) {
  const parts = [];
  for (let at = start; ; ) {
    const end = bytes.indexOf('\r\n', at);
    if (end < 0) return undefined;
    const length = parseInt(bytes.subarray(at, end), 16) || 0;
    const next = end + 2 + length + 2;
    if (bytes.length < next) return undefined;
    if (!length) return { size: next, request: { ...request, body: Buffer.concat(parts) } };
    parts.push(bytes.subarray(end + 2, end + 2 + length));
    at = next;
  }
}
