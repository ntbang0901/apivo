const { PostmanProperty } = require('#sdk/property');
const { PostmanHeaderList } = require('#sdk/header');
const { PostmanCookieList } = require('#sdk/cookie');
const { PostmanRequest } = require('#sdk/request');
const { parseJson } = require('#json');
const { byteLength } = require('#text');
const { uuid } = require('#random');
const bytes = require('#bytes');
const NAMES = require('#sdk/statuses');

class PostmanResponse extends PostmanProperty {
  static propertyName = 'response';

  constructor(options) {
    super({ ...options, id: options?.id || uuid(), disabled: undefined });
    this.update(options ?? {});
  }

  update(options) {
    const code = options.code === undefined || options.code === null ? undefined : Number(options.code);
    const put = (key, value) => {
      if (value !== undefined) this[key] = value;
    };
    put('status', options.status || (options.reason ?? NAMES[code]) || undefined);
    put('code', code);
    this._details = this.details();
    this.headers = new PostmanHeaderList(this, options.header ?? options.headers);
    put('body', options.body);
    // Body lớn chỉ đổi thành Buffer khi script thật sự đọc `stream`.
    if (options.stream !== undefined) bytes.lazyStream(this, options.stream);
    this.cookies = new PostmanCookieList(this, options.cookie);
    put('responseTime', options.responseTime);
    put('responseSize', options.responseSize ?? (options.stream === undefined ? undefined : bytes.sizeOf(options.stream)));
    put('downloadedBytes', options.downloadedBytes);
    if (options.originalRequest) this.originalRequest = new PostmanRequest(options.originalRequest);
  }

  reason() {
    return this.status || NAMES[this.code];
  }

  details() {
    if (this.code === undefined) return undefined;
    const standardName = NAMES[this.code];
    const out = { code: this.code };
    if (this.reason()) out.name = this.reason();
    if (standardName) Object.assign(out, { detail: '', standardName });
    return out;
  }

  text() {
    if (this.body !== undefined && this.body !== null) return typeof this.body === 'string' ? this.body : JSON.stringify(this.body);
    return bytes.textOf(this, this.charset());
  }

  json(reviver) {
    return parseJson(this.text(), reviver);
  }

  jsonp(reviver) {
    const text = this.text();
    const wrapped = /^[^(\[{"]*\(([\s\S]*)\)[\s;]*$/.exec(text);
    return parseJson(wrapped ? wrapped[1] : text, reviver);
  }

  charset() {
    return /charset\s*=\s*["']?([^\s;"']+)/i.exec(this.headers.get('content-type') ?? '')?.[1];
  }

  contentInfo() {
    const type = String(this.headers.get('content-type') ?? 'text/plain').split(';')[0].trim().toLowerCase();
    const extension = extensionOf(type);
    const name = /filename\*?=(?:UTF-8'')?"?([^";]+)"?/i.exec(this.headers.get('content-disposition') ?? '')?.[1];
    const isText = /^text\/|json|xml|javascript|urlencoded/.test(type);
    return {
      contentType: type,
      mimeType: isText ? 'text' : type.split('/')[0],
      mimeFormat: isText ? textFormat(type) : type.split('/')[1],
      charset: (this.charset() ?? 'utf8').toLowerCase().replace(/^utf-8$/, 'utf8'),
      fileExtension: extension,
      fileName: name ?? `response${extension ? `.${extension}` : ''}`,
    };
  }

  mime() {
    throw new Error('`Response#mime` has been discontinued, use `Response#contentInfo` instead.');
  }

  dataURI() {
    return `data:${this.contentInfo().contentType};base64, ${bytes.base64Of(this)}`;
  }

  size() {
    const length = Number(this.headers.get('content-length'));
    const body = this.headers.has('content-length') && Number.isFinite(length) ? length : this.bodySize();
    const line = `HTTP/1.1 ${this.code} ${this.reason()}\r\n\r\n`;
    const header = byteLength(line) + this.headers.contentSize();
    return { body, header, total: body + header };
  }

  bodySize() {
    if (this.body !== undefined && this.body !== null) return byteLength(this.text());
    return bytes.sizeOf(this) ?? 0;
  }

  encoding() {
    const format = this.headers.get('content-encoding');
    return { format, source: format === undefined ? undefined : 'header' };
  }

  static isResponse(value) {
    return value instanceof PostmanResponse;
  }
}

function extensionOf(type) {
  const known = { 'text/plain': 'txt', 'text/html': 'html', 'text/css': 'css', 'text/csv': 'csv', 'application/pdf': 'pdf', 'image/jpeg': 'jpeg', 'image/svg+xml': 'svg' };
  if (known[type]) return known[type];
  if (/json/.test(type)) return 'json';
  if (/xml/.test(type)) return 'xml';
  if (/javascript/.test(type)) return 'js';
  return type.split('/')[1] ?? '';
}

function textFormat(type) {
  return /(json|xml|html|javascript|css)/.exec(type)?.[1] ?? 'plain';
}

module.exports = { PostmanResponse };
