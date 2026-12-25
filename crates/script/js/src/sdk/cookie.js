const { PostmanProperty } = require('#sdk/property');
const { PostmanPropertyList } = require('#sdk/list');

const FIELDS = { domain: 'domain', path: 'path', expires: 'expires', 'max-age': 'maxAge', secure: 'secure', httponly: 'httpOnly', hostonly: 'hostOnly', samesite: 'sameSite' };
const FLAGS = new Set(['secure', 'httpOnly', 'hostOnly']);

class PostmanCookie extends PostmanProperty {
  static propertyName = 'cookie';
  static indexKey = 'name';
  static ignoreCase = true;
  static multi = true;

  constructor(options) {
    super(typeof options === 'object' ? { ...options, name: undefined, id: undefined } : undefined);
    this.update(options);
  }

  update(options) {
    const source = typeof options === 'string' ? PostmanCookie.parse(options) : (options ?? {});
    this.name = source.name ?? source.key;
    this.expires = expiry(source.expires);
    this.maxAge = source.maxAge === undefined ? undefined : Number(source.maxAge);
    this.domain = source.domain;
    this.path = source.path;
    this.secure = Boolean(source.secure);
    this.httpOnly = Boolean(source.httpOnly);
    this.hostOnly = source.hostOnly;
    this.session = source.session;
    this.value = source.value === undefined || source.value === null ? source.value : String(source.value);
    if (source.sameSite) this.sameSite = source.sameSite;
    if (source.extensions?.length) this.extensions = source.extensions;
  }

  valueOf() {
    try {
      return decodeURIComponent(this.value);
    } catch {
      return this.value;
    }
  }

  toString() {
    return PostmanCookie.stringify(this);
  }

  static isCookie(value) {
    return value instanceof PostmanCookie;
  }

  static parse(text) {
    const [pair, ...attributes] = String(text).split(';');
    const [key, value] = PostmanCookie.splitParam(pair);
    const out = { key, value, hostOnly: true };
    for (const attribute of attributes) {
      if (!attribute.trim()) continue;
      const [name, content] = PostmanCookie.splitParam(attribute);
      const field = FIELDS[name.toLowerCase()];
      if (!field) (out.extensions ??= []).push({ key: name, value: content ?? true });
      else out[field] = FLAGS.has(field) ? true : content;
      if (field === 'domain') delete out.hostOnly;
    }
    return out;
  }

  static splitParam(text) {
    const at = text.indexOf('=');
    if (at < 0) return [text.trim(), undefined];
    return [text.slice(0, at).trim(), text.slice(at + 1).trim().replace(/^"(.*)"$/, '$1')];
  }

  static unparseSingle(cookie) {
    if (!cookie) return '';
    const value = cookie.value ?? '';
    const name = cookie.name ?? cookie.key;
    return name ? `${name}=${value}` : String(value);
  }

  static unparse(cookies) {
    return (cookies?.members ?? cookies ?? []).map(PostmanCookie.unparseSingle).join('; ');
  }

  static stringify(cookie) {
    let out = PostmanCookie.unparseSingle(cookie);
    const expires = cookie.expires instanceof Date ? cookie.expires.toUTCString() : cookie.expires;
    if (expires) out += `; Expires=${expires}`;
    if (cookie.maxAge !== undefined && cookie.maxAge !== null) out += `; Max-Age=${cookie.maxAge}`;
    if (cookie.domain) out += `; Domain=${cookie.domain}`;
    if (cookie.path) out += `; Path=${cookie.path}`;
    if (cookie.secure) out += '; Secure';
    if (cookie.httpOnly) out += '; HttpOnly';
    if (cookie.sameSite) out += `; SameSite=${cookie.sameSite}`;
    return out;
  }

  // Cookie do kho cookie trả về luôn có đủ hai trường này, kể cả khi không có hạn.
  static fromView(view) {
    const cookie = new PostmanCookie(view);
    cookie.expires = view.expires === null || view.expires === undefined ? null : new Date(view.expires * 1000);
    cookie.maxAge = 0;
    return cookie;
  }
}

function expiry(value) {
  if (value === undefined || value === null || value === '') return undefined;
  const date = value instanceof Date ? value : new Date(value);
  return Number.isNaN(date.getTime()) ? undefined : date;
}

class PostmanCookieList extends PostmanPropertyList {
  constructor(parent, cookies) {
    super(PostmanCookie, parent, cookies);
  }

  static isCookieList(value) {
    return value instanceof PostmanCookieList;
  }
}

module.exports = { PostmanCookie, PostmanCookieList };
