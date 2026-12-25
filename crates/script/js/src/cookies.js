const { PostmanCookie, PostmanCookieList } = require('#sdk/cookie');
const { withCallback } = require('#host');

const seconds = (date) => Math.floor(date.getTime() / 1000);

function toView(cookie) {
  const maxAge = Number(cookie.maxAge);
  let expires = cookie.expires instanceof Date ? seconds(cookie.expires) : undefined;
  if (cookie.maxAge !== undefined && Number.isFinite(maxAge)) expires = seconds(new Date()) + maxAge;
  return {
    name: String(cookie.name ?? ''),
    value: String(cookie.value ?? ''),
    domain: cookie.domain ?? '',
    hostOnly: !cookie.domain,
    path: cookie.path ?? '',
    expires: expires ?? null,
    secure: cookie.secure,
    httpOnly: cookie.httpOnly,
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
      return change(views.map(PostmanCookie.fromView));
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
    const payload = () => {
      if (cookie === undefined || cookie === null || typeof cookie === 'function') {
        throw new TypeError('CookieJar.set() requires a valid set cookie arguments');
      }
      made = PostmanCookie.isCookie(cookie) ? cookie : new PostmanCookie(isPair ? { name: cookie, value } : cookie);
      return { cookie: toView(made) };
    };
    return this.#ask('set', url, payload, ([saved]) => saved ?? made, typeof value === 'function' ? value : callback);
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
