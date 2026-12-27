// `req` và `res` giống Node, đủ cho một mock: đọc header và body, trả lời một lần hay từng phần.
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

// Của Express, không phải của Node. Không báo thì người viết chỉ thấy "not a function" hay undefined.
const EXPRESS = {
  res: {
    status: 'res.status() là của Express; dùng res.statusCode = 201',
    json: 'res.json() là của Express; dùng res.end(JSON.stringify(data)) hoặc return { body: data }',
    send: 'res.send() là của Express; dùng res.end(chuỗi)',
  },
  req: { params: 'req.params là của Express; tách từ req.url, ví dụ req.url.split("?")[0].split("/")' },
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
  throw new RangeError(`res.statusCode là ${String(value)}, phải là số nguyên từ 200 tới 999`);
}

function checkHeader(name, value) {
  if (!/^[\w!#$%&'*+.^`|~-]+$/.test(name)) {
    throw new TypeError(`tên header "${name}" không hợp lệ: chỉ được gồm chữ không dấu, số, - và _`);
  }
  for (const one of [value].flat()) {
    if (one === undefined) throw new TypeError(`header ${name} chưa có giá trị`);
    if (/[\0-\x08\x0a-\x1f\x7f]/.test(String(one))) {
      throw new TypeError(`giá trị của header ${name} không được có dấu xuống dòng hay ký tự điều khiển`);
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
      // Body hỏng vẫn tới được code, để nó tự trả lỗi theo ý mình.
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
  // Body đã tới đủ, nên có người nghe là phát luôn ở lượt kế tiếp.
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

// `send(phần, bytes)` trả `{ closed }` khi bên gọi đã ngắt.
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
        throw new TypeError('res.write() và res.end() nhận chuỗi hoặc Buffer; muốn trả JSON thì dùng JSON.stringify()');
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
      if (sent) throw new Error('header đã gửi đi rồi nên không đặt thêm được');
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
      if (ended) throw new Error('res.write() sau khi đã gọi res.end()');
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
    // Câu trả lời đã đi đường khác, như ví dụ do phía Rust gửi.
    abandon() {
      sent = true;
      ended = true;
    },
    // Trả lời lỗi của chính mock, kèm chỗ lỗi để app ghi lại.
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
