const { PostmanProperty } = require('#sdk/property');
const { PostmanHeaderList } = require('#sdk/header');
const { PostmanCookieList } = require('#sdk/cookie');
const { PostmanRequest } = require('#sdk/request');
const { parseJson } = require('#json');
const { byteLength } = require('#text');
const { uuid } = require('#random');
const bytes = require('#bytes');
const NAMES = require('#sdk/statuses');
const contentTypes = require('#sdk/content-types');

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
    // A large body only becomes a Buffer when the script really reads `stream`.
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
    const standardName = NAMES[this.code];
    const out = {};
    if (this.code !== undefined) out.code = this.code;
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
    const contentType = String(this.headers.get('content-type') || 'text/plain').split(';')[0].trim().toLowerCase();
    const { mimeType, mimeFormat, ...extension } = contentTypes.describe(contentType);
    const name = contentTypes.fileName(this.headers.get('content-disposition') ?? '');
    return {
      contentType,
      mimeType,
      mimeFormat,
      charset: (this.charset() ?? 'utf8').toLowerCase().replace(/^utf-8$/, 'utf8'),
      ...extension,
      fileName: name ?? ['response', ...Object.values(extension)].join('.'),
    };
  }

  mime() {
    throw new Error('`Response#mime` has been discontinued, use `Response#contentInfo` instead.');
  }

  dataURI() {
    return `data:${this.contentInfo().contentType};base64, ${bytes.base64Of(this)}`;
  }

  size() {
    // The response to HEAD states the size of a body it does not send.
    const received = this.bodySize();
    const length = Number(this.headers.get('content-length'));
    const body = received && this.headers.has('content-length') && Number.isFinite(length) ? length : received;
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

module.exports = { PostmanResponse };
