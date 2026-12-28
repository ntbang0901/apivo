// `req` and `res` as in Node, enough for a mock: read headers and body, answer at once or in pieces.
const { toBytes, hostBody, lazyStream, textOf } = require('#bytes');

const STATUS_CODES = {
  100: 'Continue', 101: 'Switching Protocols', 200: 'OK', 201: 'Created', 202: 'Accepted',
  204: 'No Content', 206: 'Partial Content', 301: 'Moved Permanently', 302: 'Found', 303: 'See Other',
  304: 'Not Modified', 307: 'Temporary Redirect', 308: 'Permanent Redirect', 400: 'Bad Request',
  401: 'Unauthorized', 402: 'Payment Required', 403: 'Forbidden', 404: 'Not Found',
  405: 'Method Not Allowed', 406: 'Not Acceptable', 408: 'Request Timeout', 409: 'Conflict',
  410: 'Gone', 411: 'Length Required', 412: 'Precondition Failed', 413: 'Payload Too Large',
  415: 'Unsupported Media Type', 418: "I'm a Teapot", 422: 'Unprocessable Entity', 423: 'Locked',
  425: 'Too Early', 428: 'Precondition Required', 429: 'Too Many Requests', 500: 'Internal Server Error',
  501: 'Not Implemented', 502: 'Bad Gateway', 503: 'Service Unavailable', 504: 'Gateway Timeout',
};

// From Express, not from Node. Without saying so the author only sees "not a function" or undefined.
const EXPRESS = {
  res: {
    status: 'res.status() is from Express; use res.statusCode = 201',
    json: 'res.json() is from Express; use res.end(JSON.stringify(data)) or return { body: data }',
    send: 'res.send() is from Express; use res.end(string)',
  },
  req: { params: 'req.params is from Express; split req.url, for example req.url.split("?")[0].split("/")' },
};

function explain(target, kind) {
  for (const [name, message] of Object.entries(EXPRESS[kind])) {
    Object.defineProperty(target, name, {
      configurable: true,
      get() {
        throw new Error(message);
      },
      set(value) {
        Object.defineProperty(target, name, { value, writable: true, enumerable: true, configurable: true });
      },
    });
  }
}

function statusOf(value) {
  const status = Number(value);
  if (Number.isInteger(status) && status >= 200 && status <= 999) return status;
  throw new RangeError(`res.statusCode is ${String(value)}; it must be an integer from 200 to 999`);
}

function checkHeader(name, value) {
  if (!/^[\w!#$%&'*+.^`|~-]+$/.test(name)) {
    throw new TypeError(`the header name "${name}" is not valid: only unaccented letters, digits, - and _ are allowed`);
  }
  for (const one of [value].flat()) {
    if (one === undefined) throw new TypeError(`header ${name} has no value`);
    if (/[\0-\x08\x0a-\x1f\x7f]/.test(String(one))) {
      throw new TypeError(`the value of header ${name} may not contain line breaks or control characters`);
    }
  }
}

const asBuffer = (bytes) => globalThis.Buffer?.from(bytes.buffer, bytes.byteOffset, bytes.byteLength) ?? bytes;

function headersOf(list) {
  const out = {};
  for (const [name, value] of list) {
    const key = name.toLowerCase();
    out[key] = key in out ? `${out[key]}${key === 'cookie' ? ';' : ','} ${value}` : value;
  }
  return out;
}

function parseBody(modules, type, text) {
  if (!text) return undefined;
  const essence = type.split(';')[0].trim().toLowerCase();
  if (essence === 'application/x-www-form-urlencoded') return modules.userRequire('querystring').parse(text);
  if (essence === 'application/json' || essence.endsWith('+json')) {
    try {
      return JSON.parse(text);
    } catch {
      // A broken body still reaches the code, so it can answer the error its own way.
    }
  }
  return text;
}

function createRequest({ modules, call, handle, size }) {
  const { EventEmitter } = modules.userRequire('events');
  const req = new EventEmitter();
  const source = handle === null ? undefined : hostBody(handle, size);
  const bytes = () => (source ? toBytes(source) : new Uint8Array());
  let encoding;
  let flowing = false;
  let decoded;
  const chunk = () => (encoding ? asBuffer(bytes()).toString(encoding) : asBuffer(bytes()));
  const headers = headersOf(call.headers);
  const text = () => {
    if (!source) return '';
    if (decoded === undefined) {
      const holder = {};
      lazyStream(holder, source);
      decoded = textOf(holder);
    }
    return decoded;
  };
  Object.assign(req, {
    method: call.method,
    url: call.url,
    httpVersion: '1.1',
    headers,
    rawHeaders: call.headers.flat(),
    query: call.query,
    body: call.tooLarge ? undefined : parseBody(modules, headers['content-type'] ?? '', text()),
    text: () => Promise.resolve(text()),
    setEncoding(value) {
      encoding = value;
      return req;
    },
    async *[Symbol.asyncIterator]() {
      if (size) yield chunk();
    },
  });
  // The body has fully arrived, so once someone listens it is emitted on the next turn.
  req.on('newListener', (name) => {
    if (flowing || (name !== 'data' && name !== 'end')) return;
    flowing = true;
    Promise.resolve().then(() => {
      if (size) req.emit('data', chunk());
      req.emit('end');
    });
  });
  explain(req, 'req');
  return { req, text };
}

// `send(part, bytes)` returns `{ closed }` when the caller has disconnected.
function createResponse({ modules, send }) {
  const { EventEmitter } = modules.userRequire('events');
  const res = new EventEmitter();
  const headers = new Map();
  let sent = false;
  let ended = false;
  let closed = false;

  const headerList = () =>
    [...headers.values()].flatMap(([name, value]) => [value].flat().map((one) => [name, String(one)]));

  function push(chunk, encoding, isEnd, extra) {
    let text;
    let bytes;
    if (typeof chunk === 'string' && !(encoding && !/^utf-?8$/i.test(encoding))) text = chunk;
    else if (chunk !== undefined && chunk !== null) {
      const data = typeof chunk === 'string' ? globalThis.Buffer.from(chunk, encoding) : chunk;
      if (!ArrayBuffer.isView(data) && !(data instanceof ArrayBuffer)) {
        throw new TypeError('res.write() and res.end() take a string or Buffer; to return JSON use JSON.stringify()');
      }
      const view = data instanceof ArrayBuffer ? new Uint8Array(data) : new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
      bytes = view.buffer.slice(view.byteOffset, view.byteOffset + view.byteLength);
    }
    const head = sent ? undefined : { status: statusOf(res.statusCode), headers: headerList() };
    sent = true;
    ended = isEnd;
    const answer = send({ head, text, end: isEnd, ...extra }, bytes);
    if (answer.closed && !closed) {
      closed = true;
      res.emit('close');
    }
    return !answer.closed;
  }

  const later = (callback) => {
    if (typeof callback === 'function') Promise.resolve().then(callback);
  };

  Object.defineProperties(res, {
    headersSent: { get: () => sent },
    writableEnded: { get: () => ended },
    finished: { get: () => ended },
    destroyed: { get: () => closed },
  });
  Object.assign(res, {
    statusCode: 200,
    setHeader(name, value) {
      if (sent) throw new Error('the headers have already been sent, so no more can be set');
      checkHeader(String(name), value);
      headers.set(String(name).toLowerCase(), [String(name), value]);
      return res;
    },
    getHeader: (name) => headers.get(String(name).toLowerCase())?.[1],
    getHeaders: () => Object.fromEntries([...headers].map(([key, [, value]]) => [key, value])),
    hasHeader: (name) => headers.has(String(name).toLowerCase()),
    removeHeader(name) {
      headers.delete(String(name).toLowerCase());
    },
    writeHead(status, reason, more) {
      res.statusCode = status;
      const given = typeof reason === 'object' ? reason : more;
      const pairs = Array.isArray(given) ? given : Object.entries(given ?? {});
      for (const [name, value] of pairs) res.setHeader(name, value);
      return res;
    },
    flushHeaders() {
      if (!sent) push(undefined, undefined, false);
    },
    write(chunk, encoding, callback) {
      if (ended) throw new Error('res.write() after res.end() was called');
      const open = push(chunk, typeof encoding === 'string' ? encoding : undefined, false);
      later(typeof encoding === 'function' ? encoding : callback);
      return open;
    },
    end(chunk, encoding, callback) {
      if (ended) return res;
      const last = typeof chunk === 'function' ? undefined : chunk;
      push(last, typeof encoding === 'string' ? encoding : undefined, true);
      later([chunk, encoding, callback].find((one) => typeof one === 'function'));
      Promise.resolve().then(() => res.emit('finish'));
      return res;
    },
    // The response already went another way, such as an example sent by the Rust side.
    abandon() {
      sent = true;
      ended = true;
    },
    // The mock's own error response, with the place so the app can record it.
    fail(error) {
      if (ended) return;
      if (sent) push(undefined, undefined, true, { error });
      else {
        headers.clear();
        headers.set('content-type', ['Content-Type', 'application/json']);
        res.statusCode = 500;
        push(JSON.stringify({ error: { name: 'mockScriptError', ...error } }), undefined, true, { error });
      }
    },
  });
  Object.defineProperty(res, 'fail', { enumerable: false });
  Object.defineProperty(res, 'abandon', { enumerable: false });
  explain(res, 'res');
  return { res, headerList };
}

module.exports = { createRequest, createResponse, STATUS_CODES };
