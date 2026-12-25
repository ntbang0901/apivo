const { PostmanProperty, plain } = require('#sdk/property');
const { PostmanHeader, PostmanHeaderList } = require('#sdk/header');
const { PostmanUrl } = require('#sdk/url');
const { PostmanRequestBody } = require('#sdk/body');
const { PostmanRequestAuth } = require('#sdk/auth');
const { byteLength } = require('#text');

class PostmanRequest extends PostmanProperty {
  static propertyName = 'request';

  constructor(options) {
    const source = typeof options === 'string' || PostmanUrl.isUrl(options) ? { url: options } : options;
    super(source?.description === undefined ? undefined : { description: source.description });
    this.url = new PostmanUrl();
    this.headers = new PostmanHeaderList(this);
    this.method = 'GET';
    this.update(source);
  }

  update(options) {
    if (!options || typeof options !== 'object') return;
    if (options.url) this.url = PostmanUrl.isUrl(options.url) ? options.url : new PostmanUrl(options.url);
    const headers = options.header ?? options.headers;
    if (options.header) this.headers.repopulate(headers);
    if (options.method) this.method = String(options.method).toUpperCase();
    // `body: null` trong file vẫn là một body rỗng, để script điền vào được.
    if (options.body !== undefined) this.body = new PostmanRequestBody(options.body || undefined);
    if (options.auth) this.auth = new PostmanRequestAuth(options.auth, this);
  }

  authorizeUsing(type, params) {
    if (type === undefined) return;
    if (type === null) {
      delete this.auth;
      return;
    }
    if (type && typeof type === 'object') {
      const { type: kind, ...rest } = type;
      // Thông tin nằm cùng cấp với `type`, hoặc nằm trong khóa mang tên kiểu xác thực như trong file collection.
      this.authorizeUsing(kind, rest[kind] !== null && typeof rest[kind] === 'object' ? rest[kind] : rest);
      return;
    }
    this.auth ??= new PostmanRequestAuth(undefined, this);
    this.auth.clear(type);
    this.auth.use(type || 'noauth', params);
  }

  getHeaders(options) {
    const out = {};
    for (const header of this.headers.members) {
      if (options?.enabled && header.disabled) continue;
      if (options?.sanitizeKeys && !header.key) continue;
      const key = options?.ignoreCase ? header.key.toLowerCase() : header.key;
      if (options?.multiValue !== false && Object.hasOwn(out, key)) out[key] = [out[key]].flat().concat(header.value);
      else out[key] = header.value;
    }
    return out;
  }

  forEachHeader(visit) {
    this.headers.each((header) => visit(header, this));
  }

  addHeader(header) {
    this.headers.add(header);
  }

  removeHeader(name, options) {
    const key = String(name);
    const wanted = options?.ignoreCase ? (header) => header.key.toLowerCase() === key.toLowerCase() : (header) => header.key === key;
    this.headers.remove(wanted);
  }

  upsertHeader(header) {
    if (!header?.key) return;
    const found = this.headers.members.find((item) => item.key === header.key);
    if (found) found.value = header.value;
    else this.headers.add(header);
  }

  addQueryParams(params) {
    this.url.addQueryParams(params);
  }

  removeQueryParams(params) {
    this.url.removeQueryParams(params);
  }

  size() {
    const line = `${this.method} ${this.url.getPathWithQuery()} HTTP/1.1\r\n\r\n`;
    const body = this.body ? byteLength(this.body.toString()) : 0;
    const header = byteLength(line) + this.headers.contentSize();
    return { body, header, total: body + header, source: 'COMPUTED' };
  }

  toJSON() {
    const out = { url: plain(this.url) };
    const headers = plain(this.headers);
    if (!Array.isArray(headers) || headers.length) out.header = headers;
    for (const key of ['method', 'body', 'auth', 'description']) if (this[key]) out[key] = plain(this[key]);
    return out;
  }

  clone() {
    return new PostmanRequest(this.toJSON());
  }

  static isRequest(value) {
    return value instanceof PostmanRequest;
  }
}

module.exports = { PostmanRequest, PostmanHeader };
