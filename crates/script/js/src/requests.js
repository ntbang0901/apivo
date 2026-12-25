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
    // Cỡ sau khi giải nén: đây là con số script dùng để kiểm "body không quá lớn".
    responseSize: view.bodySize,
    downloadedBytes: view.size,
    stream: hostBody(view.body, view.bodySize),
  });
}

// URL có cả các phần đã tách lẫn `raw` chưa thay biến đường dẫn, để bên đọc dùng cách nào cũng ra một kết quả.
function urlJson(url) {
  if (typeof url === 'string') return url;
  const parsed = PostmanUrl.isUrl(url) ? url : new PostmanUrl(url);
  return { raw: parsed.print(false, true), ...parsed.toJSON() };
}

function headerList(headers) {
  const list = PostmanHeaderList.isPropertyList(headers) ? headers : new PostmanHeaderList(undefined, headers || []);
  return list.members;
}

// Header do script thêm thay cho header cùng tên khác chữ hoa thường, ở đúng chỗ của header cũ. Hai header do người dùng
// gõ tay (`typed`) thì gửi cả hai.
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
  // Script gán null thì trên dây là chữ "null".
  return out.map((header) => (header.value === null ? { ...plain(header), value: 'null' } : plain(header)));
}

// Postman gửi `raw` là object dưới dạng JSON, dù `body.toString()` chỉ cho ra "[object Object]".
function bodyJson(body) {
  if (body === undefined) return undefined;
  if (!body) return null;
  const out = (body instanceof PostmanRequestBody ? body : new PostmanRequestBody(plain(body))).toJSON();
  if (typeof out.raw === 'object' && out.raw !== null) out.raw = JSON.stringify(out.raw);
  return out;
}

// Token chưa có thì không gửi header, thay vì gửi header rỗng.
function withKnownHeaders(source) {
  const { header } = source;
  if (!header || typeof header !== 'object' || Array.isArray(header) || PostmanHeaderList.isPropertyList(header)) return source;
  const known = Object.entries(header).filter(([, value]) => value !== undefined && value !== null);
  return { ...source, header: Object.fromEntries(known) };
}

// Header chép từ request đã gửi: hai header này nói về request cũ, để lại thì server chờ một body không bao giờ tới.
const isOwn = ({ key, system }) => !(system && /^(content-length|host)$/i.test(key));

// `pm.sendRequest`: có callback thì trả `chain`, không có thì trả Promise.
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

// `pm.execution.runRequest`. Request con dùng biến của script này, và script thấy ngay những biến nó đã đổi.
function createRunner(host, variables) {
  return (id, options, callback) => {
    const run = async () => {
      if (typeof id !== 'string' || !id) throw new TypeError('pm.execution.runRequest() cần ID hoặc tên của request');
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
