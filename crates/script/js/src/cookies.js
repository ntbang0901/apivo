const { PostmanCookie, PostmanCookieList } = require('#sdk/cookie');
const { withCallback } = require('#host');

const seconds = (date) => Math.floor(date.getTime() / 1000);

// PostmanCookie holds the encoded value, while the jar has to receive exactly the text the script passed.
function written(source) {
  if (typeof source !== 'string') return { name: source.name ?? source.key, value: source.value };
  const [pair] = source.split(';');
  const at = pair.indexOf('=');
  return { name: pair.slice(0, Math.max(at, 0)).trim(), value: pair.slice(at + 1).trim() };
}

function toView(cookie, { name, value }) {
  return {
    name: String(name ?? ''),
    value: String(value ?? ''),
    domain: String(cookie.domain ?? ''),
    hostOnly: cookie.hostOnly === true,
    path: String(cookie.path ?? ''),
    expires: cookie.expires instanceof Date ? seconds(cookie.expires) : null,
    maxAge: PostmanCookie.age(cookie),
    secure: Boolean(cookie.secure),
    httpOnly: Boolean(cookie.httpOnly),
    sameSite: cookie.sameSite ?? null,
  };
}

class PostmanCookieJar {
  #host;

  constructor(host) {
    this.#host = host;
  }

  #ask(command, url, payload, change, callback) {
    const run = async () => {
      if (!url || !(typeof url === 'string' || typeof url.toString === 'function')) {
        throw new TypeError(`CookieJar.${command}() requires a valid url`);
      }
      const views = await this.#host.call('cookies', { command, url: String(url), ...payload() });
      // A cookie from the jar only has an expiry when set with Expires; Max-Age stays an age.
      return change(views.map((view) => PostmanCookie.fromView(view.maxAge > 0 ? { ...view, expires: null } : view)));
    };
    return withCallback(run(), callback);
  }

  #name(command, name) {
    if (typeof name !== 'string') throw new TypeError(`CookieJar.${command}() requires cookie name to be a string`);
    return { name };
  }

  get(url, name, callback) {
    const read = ([cookie]) => (cookie ? cookie.valueOf() : null);
    return this.#ask('get', url, () => this.#name('get', name), read, callback);
  }

  getAll(url, options, callback) {
    const wanted = typeof options === 'function' ? {} : (options ?? {});
    const keep = (cookie) => !(wanted.http === false && cookie.httpOnly) && !(wanted.secure === false && cookie.secure);
    const read = (cookies) => new PostmanCookieList(undefined, cookies.filter(keep));
    return this.#ask('getAll', url, () => ({}), read, typeof options === 'function' ? options : callback);
  }

  set(url, cookie, value, callback) {
    const isPair = typeof cookie === 'string' && value !== undefined && typeof value !== 'function';
    let made;
    // The jar turns Max-Age into an expiry; the script only sees an expiry it set itself.
    const keepExpiry = ([saved]) => (saved ? Object.assign(saved, { expires: made.expires ?? null }) : made);
    const payload = () => {
      if (cookie === undefined || cookie === null || typeof cookie === 'function') {
        throw new TypeError('CookieJar.set() requires a valid set cookie arguments');
      }
      const source = isPair ? { name: cookie, value } : cookie;
      made = PostmanCookie.isCookie(source) ? source : new PostmanCookie(source);
      return { cookie: toView(made, written(source)) };
    };
    return this.#ask('set', url, payload, keepExpiry, typeof value === 'function' ? value : callback);
  }

  unset(url, name, callback) {
    return this.#ask('unset', url, () => this.#name('unset', name), () => undefined, callback);
  }

  clear(url, callback) {
    return this.#ask('clear', url, () => ({}), () => undefined, callback);
  }
}

function createCookies(views, host) {
  const list = new PostmanCookieList(undefined, views.map(PostmanCookie.fromView));
  Object.defineProperty(list, 'jar', { value: () => new PostmanCookieJar(host), configurable: true });
  return list;
}

module.exports = { createCookies };
