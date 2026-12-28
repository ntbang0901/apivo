const { PostmanRequest } = require('#sdk/request');
const { PostmanHeaderList } = require('#sdk/header');
const { PostmanResponse } = require('#sdk/response');
const { PostmanCookie, PostmanCookieList } = require('#sdk/cookie');
const { PostmanUrl } = require('#sdk/url');
const { PostmanRequestBody } = require('#sdk/body');
const { plain } = require('#sdk/property');
const { hostBody } = require('#bytes');
const { toError, withCallback } = require('#host');

function toResponse(view) {
  if (!view) return new PostmanResponse();
  return new PostmanResponse({
    code: view.status,
    status: view.reason,
    header: view.headers,
    responseTime: view.timeMs,
    // The size after decompression: the number scripts use to check "the body is not too large".
    responseSize: view.bodySize,
    downloadedBytes: view.size,
    stream: hostBody(view.body, view.bodySize),
  });
}

// The URL has both the split parts and `raw` with path variables unreplaced, so a reader gets the same result either way.
function urlJson(url) {
  if (typeof url === 'string') return url;
  const parsed = PostmanUrl.isUrl(url) ? url : new PostmanUrl(url);
  return { raw: parsed.print(false, true), ...parsed.toJSON() };
}

function headerList(headers) {
  const list = PostmanHeaderList.isPropertyList(headers) ? headers : new PostmanHeaderList(undefined, headers || []);
  return list.members;
}

// A header added by a script replaces a same-named header of different letter case, in its place. Two headers typed by
// the user (`typed`) are both sent.
function headerJson(headers, typed) {
  const out = [];
  for (const header of headers) {
    const name = String(header.key).toLowerCase();
    const isOld = (other) =>
      !other.disabled && other.key !== header.key && String(other.key).toLowerCase() === name && !(typed.has(other) && typed.has(header));
    const at = header.disabled ? -1 : out.findIndex(isOld);
    if (at < 0) out.push(header);
    else out.splice(at, out.length, header, ...out.slice(at + 1).filter((other) => !isOld(other)));
  }
  // A script assigning null puts the text "null" on the wire.
  return out.map((header) => (header.value === null ? { ...plain(header), value: 'null' } : plain(header)));
}

// An object `raw` is sent as JSON, although `body.toString()` only gives "[object Object]".
function bodyJson(body) {
  if (body === undefined) return undefined;
  if (!body) return null;
  const out = (body instanceof PostmanRequestBody ? body : new PostmanRequestBody(plain(body))).toJSON();
  if (typeof out.raw === 'object' && out.raw !== null) out.raw = JSON.stringify(out.raw);
  return out;
}

// Without a token no header is sent, rather than an empty one.
function withKnownHeaders(source) {
  const { header } = source;
  if (!header || typeof header !== 'object' || Array.isArray(header) || PostmanHeaderList.isPropertyList(header)) return source;
  const known = Object.entries(header).filter(([, value]) => value !== undefined && value !== null);
  return { ...source, header: Object.fromEntries(known) };
}

// Headers copied from a sent request: these two describe the old request and would make the server wait for a body that never comes.
const isOwn = ({ key, system }) => !(system && /^(content-length|host)$/i.test(key));

// `pm.sendRequest`: with a callback it returns `chain`, without one a Promise.
function createSender(host, chain) {
  return (source, callback) => {
    const run = async () => {
      if (!source) throw new Error('sendrequest: nothing to request');
      const request = PostmanRequest.isRequest(source) ? source : new PostmanRequest(withKnownHeaders(source));
      if (!request.url?.getHost?.() && typeof request.url !== 'string') throw new Error('runtime: request url is empty');
      const reply = await host.call('send', {
        ...request.toJSON(),
        url: urlJson(request.url),
        header: headerJson(request === source ? request.headers.members : request.headers.members.filter(isOwn), new Set()),
        body: bodyJson(request.body),
      });
      const cookies = new PostmanCookieList(undefined, reply.cookies.map(PostmanCookie.fromView));
      return { response: toResponse(reply.response), cookies };
    };
    const sending = run();
    if (typeof callback !== 'function') return sending.then(({ response }) => response);
    sending.then(
      ({ response, cookies }) => callback(null, response, { cookies }),
      (error) => callback(error),
    );
    return chain();
  };
}

// `pm.execution.runRequest`. The child request uses this script's variables, and the script sees what it changed right away.
function createRunner(host, variables) {
  return (id, options, callback) => {
    const run = async () => {
      if (typeof id !== 'string' || !id) throw new TypeError('pm.execution.runRequest() needs a request ID or name');
      const call = { request: id, variables: options?.variables ?? {}, scopes: variables.read() };
      const { reply, error, changes } = await host.call('run', call);
      variables.apply(changes);
      if (error) throw toError(error);
      return reply ? toResponse(reply.response) : null;
    };
    return withCallback(run(), typeof options === 'function' ? options : callback);
  };
}

module.exports = { toResponse, urlJson, headerList, headerJson, bodyJson, createSender, createRunner };
