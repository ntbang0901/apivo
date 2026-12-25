const { define, need, usv, pairs } = require('web/idl');
const rust = native('url');

// Thứ tự các phần trong mảng mà phía Rust trả về.
const HREF = 0, ORIGIN = 1, PROTOCOL = 2, USERNAME = 3, PASSWORD = 4, HOST = 5, HOSTNAME = 6, PORT = 7, PATHNAME = 8,
  SEARCH = 9, HASH = 10;

let link, reload;

class URLSearchParams {
  #list = [];
  #onChange = null;

  static {
    link = (params, query, onChange) => {
      params.#list = rust.parseQuery(query);
      params.#onChange = onChange;
      return params;
    };
    reload = (params, query) => { params.#list = rust.parseQuery(query); };
    pairs(this, params => params.#list);
  }

  constructor(init = undefined) {
    if (init === undefined) return;
    if ((typeof init === 'object' && init !== null) || typeof init === 'function') {
      const iterate = init[Symbol.iterator];
      if (iterate != null) {
        if (typeof iterate !== 'function') throw new TypeError('Giá trị khởi tạo không lặp được');
        for (const item of init) {
          if ((typeof item !== 'object' && typeof item !== 'function') || item === null || typeof item[Symbol.iterator] !== 'function') {
            throw new TypeError('Mỗi phần tử phải là một cặp [tên, giá trị]');
          }
          const pair = [...item];
          if (pair.length !== 2) throw new TypeError('Mỗi phần tử phải là một cặp [tên, giá trị]');
          this.#list.push([usv(pair[0]), usv(pair[1])]);
        }
      } else {
        const seen = new Map();
        for (const key of Reflect.ownKeys(init)) {
          if (!Object.getOwnPropertyDescriptor(init, key)?.enumerable) continue;
          seen.set(usv(key), usv(init[key]));
        }
        this.#list = [...seen];
      }
      return;
    }
    const text = usv(init);
    this.#list = rust.parseQuery(text.startsWith('?') ? text.slice(1) : text);
  }

  #changed() {
    this.#onChange?.(this.toString());
  }

  get size() {
    return this.#list.length;
  }

  append(name, value) {
    this.#list;
    need(arguments, 2, 'append');
    this.#list.push([usv(name), usv(value)]);
    this.#changed();
  }

  delete(name, value = undefined) {
    this.#list;
    need(arguments, 1, 'delete');
    const key = usv(name), only = value === undefined ? undefined : usv(value);
    // Sửa tại chỗ, để vòng lặp đang chạy thấy đúng vị trí của nó.
    for (let i = 0; i < this.#list.length;) {
      const [k, v] = this.#list[i];
      if (k === key && (only === undefined || v === only)) this.#list.splice(i, 1);
      else i++;
    }
    this.#changed();
  }

  get(name) {
    this.#list;
    need(arguments, 1, 'get');
    const key = usv(name);
    return this.#list.find(([k]) => k === key)?.[1] ?? null;
  }

  getAll(name) {
    this.#list;
    need(arguments, 1, 'getAll');
    const key = usv(name);
    return this.#list.filter(([k]) => k === key).map(([, v]) => v);
  }

  has(name, value = undefined) {
    this.#list;
    need(arguments, 1, 'has');
    const key = usv(name), only = value === undefined ? undefined : usv(value);
    return this.#list.some(([k, v]) => k === key && (only === undefined || v === only));
  }

  set(name, value) {
    this.#list;
    need(arguments, 2, 'set');
    const key = usv(name), text = usv(value);
    const first = this.#list.findIndex(([k]) => k === key);
    if (first < 0) {
      this.#list.push([key, text]);
    } else {
      this.#list[first][1] = text;
      for (let i = this.#list.length - 1; i > first; i--) if (this.#list[i][0] === key) this.#list.splice(i, 1);
    }
    this.#changed();
  }

  sort() {
    this.#list.sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0));
    this.#changed();
  }

  toString() {
    return rust.serializeQuery(this.#list);
  }
}
define(URLSearchParams);

const invalid = (input, base) => {
  const error = new TypeError('Invalid URL');
  // Script viết cho Node thường xét "code" chứ không xét nội dung thông báo.
  error.code = 'ERR_INVALID_URL';
  error.input = input;
  if (base !== undefined) error.base = base;
  return error;
};

class URL {
  #parts;
  #params = null;

  static canParse(url, base = undefined) {
    need(arguments, 1, 'canParse');
    return rust.parse(usv(url), base === undefined ? undefined : usv(base)) != null;
  }

  static parse(url, base = undefined) {
    need(arguments, 1, 'parse');
    try {
      return new URL(url, base);
    } catch (e) {
      if (e?.code === 'ERR_INVALID_URL') return null;
      throw e;
    }
  }

  constructor(url, base = undefined) {
    need(arguments, 1, 'URL');
    const input = usv(url), from = base === undefined ? undefined : usv(base);
    const found = rust.parse(input, from);
    if (!found) throw invalid(input, from);
    this.#parts = found;
  }

  #set(name, value) {
    this.#parts = rust.set(this.#parts[HREF], name, usv(value));
  }

  get href() { return this.#parts[HREF]; }
  set href(value) {
    this.#parts;
    const input = usv(value), found = rust.parse(input, undefined);
    if (!found) throw invalid(input);
    this.#parts = found;
    if (this.#params) reload(this.#params, found[SEARCH].slice(1));
  }

  get origin() { return this.#parts[ORIGIN]; }

  get protocol() { return this.#parts[PROTOCOL]; }
  set protocol(value) { this.#set('protocol', value); }

  get username() { return this.#parts[USERNAME]; }
  set username(value) { this.#set('username', value); }

  get password() { return this.#parts[PASSWORD]; }
  set password(value) { this.#set('password', value); }

  get host() { return this.#parts[HOST]; }
  set host(value) { this.#set('host', value); }

  get hostname() { return this.#parts[HOSTNAME]; }
  set hostname(value) { this.#set('hostname', value); }

  get port() { return this.#parts[PORT]; }
  set port(value) { this.#set('port', value); }

  get pathname() { return this.#parts[PATHNAME]; }
  set pathname(value) { this.#set('pathname', value); }

  get search() { return this.#parts[SEARCH]; }
  set search(value) {
    this.#set('search', value);
    if (this.#params) reload(this.#params, this.#parts[SEARCH].slice(1));
  }

  get searchParams() {
    return (this.#params ??= link(new URLSearchParams(), this.#parts[SEARCH].slice(1), query => this.#set('search', query)));
  }

  get hash() { return this.#parts[HASH]; }
  set hash(value) { this.#set('hash', value); }

  toString() {
    return this.#parts[HREF];
  }

  toJSON() {
    return this.#parts[HREF];
  }
}
define(URL);

module.exports = { URL, URLSearchParams };
