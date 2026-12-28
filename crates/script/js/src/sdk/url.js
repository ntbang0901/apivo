const { PropertyBase, PostmanProperty } = require('#sdk/property');
const { PostmanPropertyList } = require('#sdk/list');
const { PostmanVariableList } = require('#sdk/variable');

class PostmanQueryParam extends PostmanProperty {
  static propertyName = 'queryParam';
  static indexKey = 'key';
  static multi = true;

  constructor(options) {
    super(typeof options === 'object' ? options : undefined);
    this.update(options);
  }

  update(options) {
    const source = typeof options === 'string' ? parsePair(options) : options;
    this.key = source?.key ?? null;
    this.value = source?.value ?? null;
    if (source?.system) this.system = true;
  }

  valueOf() {
    return this.value ?? '';
  }

  toString() {
    return PostmanQueryParam.unparseSingle(this);
  }

  static parse(text) {
    return String(text).split('&').map(parsePair);
  }

  static parseSingle(text) {
    return parsePair(text);
  }

  static unparse(params) {
    let list = params?.members ?? params ?? [];
    if (!Array.isArray(list)) list = Object.entries(list).map(([key, value]) => ({ key, value }));
    return list
      .filter((param) => !param.disabled)
      .map(PostmanQueryParam.unparseSingle)
      .join('&');
  }

  static unparseSingle(param) {
    if (!param) return '';
    const key = escapeOutside(/\{\{[^{}]*\}\}|[&#=]/g, param.key ?? '');
    if (param.value === null || param.value === undefined) return key;
    return `${key}=${escapeOutside(/\{\{[^{}]*\}\}|[&#]/g, param.value)}`;
  }
}

// Only encodes the marks that would break splitting the query, as when sending. Variable names in {{...}} are left alone.
function escapeOutside(marks, text) {
  return String(text).replace(marks, (found) => (found.length > 1 ? found : encodeURIComponent(found)));
}

function parsePair(text) {
  if (text === '') return { key: null, value: null };
  const at = text.indexOf('=');
  if (at < 0) return { key: text, value: null };
  return { key: text.slice(0, at), value: text.slice(at + 1) };
}

const PATH_VARIABLE = /^:([^.]+)(.*)$/s;

class PostmanUrl extends PropertyBase {
  static propertyName = 'url';

  constructor(options) {
    super();
    this.update(options);
  }

  update(options) {
    let source = options ?? {};
    const isText = typeof (source.href ?? source) === 'string';
    if (typeof source === 'string') source = PostmanUrl.parse(source);
    // A standard `URL` object: its `host` already includes the port, so the parts cannot be read one by one.
    else if (typeof source.href === 'string') source = PostmanUrl.parse(source.href);
    // An object with only `raw`: that string is read here.
    else if (source.raw && source.host === undefined && source.path === undefined) {
      source = { ...PostmanUrl.parse(String(source.raw)), ...dropUndefined(source) };
    }
    this.auth = source.auth ? { user: source.auth.user, password: source.auth.password } : undefined;
    this.protocol = typeof source.protocol === 'string' ? source.protocol.replace(/:?\/\/$|:$/, '') : undefined;
    this.port = source.port === undefined || source.port === null || source.port === '' ? undefined : String(source.port);
    this.path = segments(source.path, '/');
    this.hash = source.hash ?? undefined;
    this.host = segments(source.host, '.');
    this.query = new PostmanPropertyList(PostmanQueryParam, this, source.query ?? []);
    this.variables = new PostmanVariableList(this, source.variable ?? source.variables ?? (isText ? pathVariables(this.path) : []));
  }

  addQueryParams(params) {
    const isParam = params && typeof params === 'object' && !Array.isArray(params) && !PostmanPropertyList.isPropertyList(params);
    this.query.populate(isParam ? [params] : params);
  }

  removeQueryParams(params) {
    for (const param of [params].flat()) this.query.remove(typeof param === 'string' ? param : param?.key);
  }

  getHost() {
    return join(this.host, '.');
  }

  getPath(options) {
    const unresolved = options === true || options?.unresolved;
    if (typeof this.path === 'string') return this.path[0] === '/' ? this.path : `/${this.path}`;
    const parts = this.path ?? [];
    return `/${(unresolved ? parts : parts.map((part) => this.resolve(part))).join('/')}`;
  }

  // The same rules as when sending: the name stops at the first dot, a disabled variable is still used, an empty value keeps `:name`.
  resolve(part) {
    const [, name, rest] = PATH_VARIABLE.exec(part) ?? [];
    if (name === undefined) return part;
    const value = this.variables?.members?.findLast((item) => (item.key ?? item.id) === name)?.get();
    return value === undefined || value === null || value === '' ? part : value + rest;
  }

  getQueryString() {
    return PostmanQueryParam.unparse(this.query);
  }

  getPathWithQuery() {
    const query = this.getQueryString();
    return this.getPath() + (query ? `?${query}` : '');
  }

  getRemote(options) {
    const port = this.port || (options === true || options?.forcePort ? (this.protocol === 'https' ? '443' : '80') : '');
    return this.getHost() + (port ? `:${port}` : '');
  }

  getOAuth1BaseUrl() {
    const port = this.port && this.port !== (this.protocol === 'https' ? '443' : '80') ? `:${this.port}` : '';
    return `${(this.protocol || 'http').toLowerCase()}://${this.getHost().toLowerCase()}${port}${this.getPath()}`;
  }

  getRaw() {
    throw new Error('`Url#getRaw` has been discontinued, use `Url#toString` instead.');
  }

  toString(forceProtocol) {
    return this.print(forceProtocol, false);
  }

  print(forceProtocol, unresolved) {
    let out = '';
    if (this.protocol) out += `${this.protocol}://`;
    else if (forceProtocol) out += 'http://';
    const password = this.auth?.password ?? undefined;
    if (this.auth?.user) out += this.auth.user + (password === undefined ? '' : `:${password}`) + '@';
    if (this.host) out += this.getHost();
    if (this.port) out += `:${this.port}`;
    if (this.path) out += this.getPath(unresolved);
    if (this.query?.members ? this.query.members.some((param) => !param.disabled) : this.query) {
      out += `?${PostmanQueryParam.unparse(this.query)}`;
    }
    if (typeof this.hash === 'string') out += `#${this.hash}`;
    return out;
  }

  static isUrl(value) {
    return value instanceof PostmanUrl;
  }

  // Not the standard URL: the string still has {{variables}} and nothing is encoded or changed.
  static parse(text) {
    let rest = String(text).trimStart();
    const out = { raw: rest };
    const kept = [];
    // : / ? # @ inside {{...}} are not separators.
    rest = rest.replace(/\{\{[^{}]*?\}\}/g, (found) => `\u0000${kept.push(found) - 1}\u0000`);
    const back = (part) => part?.replace(/\u0000(\d+)\u0000/g, (_, at) => kept[at]);
    const cut = (mark) => {
      const at = rest.indexOf(mark);
      if (at < 0) return undefined;
      const tail = rest.slice(at + mark.length);
      rest = rest.slice(0, at);
      return tail;
    };
    out.hash = back(cut('#'));
    out.query = cut('?')
      ?.split('&')
      .map(parsePair)
      .map(({ key, value }) => ({ key: back(key) ?? null, value: back(value) ?? null }));
    rest = rest.replace(/\\/g, '/');
    const scheme = rest.indexOf('://');
    if (scheme >= 0) {
      out.protocol = back(rest.slice(0, scheme));
      rest = rest.slice(scheme + 3);
    }
    out.path = cut('/')?.split('/').map(back);
    const at = rest.lastIndexOf('@');
    if (at >= 0) {
      const colon = rest.slice(0, at).indexOf(':');
      const user = back(colon < 0 ? rest.slice(0, at) : rest.slice(0, colon));
      out.auth = { user, password: colon < 0 ? undefined : back(rest.slice(colon + 1, at)) };
      rest = rest.slice(at + 1);
    }
    const port = rest.match(/:([^:\]]*)$/);
    if (port) {
      out.port = back(port[1]);
      rest = rest.slice(0, port.index);
    }
    if (rest) out.host = rest.split('.').map(back);
    return out;
  }
}

function dropUndefined(source) {
  return Object.fromEntries(Object.entries(source).filter(([, value]) => value !== undefined));
}

function segments(value, mark) {
  if (value === undefined || value === null) return undefined;
  if (typeof value !== 'string') return Array.isArray(value) ? value.map((part) => part?.value ?? part) : undefined;
  return (mark === '/' ? value.replace(/^\//, '') : value).split(mark);
}

function join(value, mark) {
  return Array.isArray(value) ? value.join(mark) : String(value ?? '');
}

function pathVariables(path) {
  const names = (path ?? []).map((part) => PATH_VARIABLE.exec(part)?.[1]).filter(Boolean);
  return [...new Set(names)].map((key) => ({ key }));
}

module.exports = { PostmanUrl, PostmanQueryParam };
