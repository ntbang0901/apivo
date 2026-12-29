// Globals from before `pm`. Old collections still use them a lot.
const sugar = require('#sugar');
const { PostmanRequest } = require('#sdk/request');
const { nameFormerly } = require('#sdk/scope');

function toObject(scope) {
  const out = {};
  for (const { key, value } of scope?.values ?? []) out[key] = value;
  nameFormerly(out, Object.entries(scope?.formerKeys ?? {}));
  return out;
}

function legacyRequest(input) {
  // Captured from the original request, not from pm.request: this variable is not updated when a script changes the request.
  const request = new PostmanRequest(input.request);
  const { body } = request;
  let data = {};
  if (body?.mode === 'raw') data = body.toString() || {};
  else if (body?.urlencoded || body?.formdata) data = body[body.mode].toObject(true);
  return {
    id: input.info.requestId,
    name: input.info.requestName,
    description: request.description?.toString(),
    headers: request.headers.toObject(true),
    method: request.method,
    url: request.url.toString(),
    data,
  };
}

function install({ input, pm, modules, state, lazyGlobal }) {
  const environment = toObject(input.scopes.environment);
  const globals = toObject(input.scopes.globals);
  state.legacyTests = {};

  lazyGlobal('tests', () => state.legacyTests);
  lazyGlobal('environment', () => environment);
  lazyGlobal('globals', () => globals);
  lazyGlobal('data', () => toObject(input.scopes.data));
  lazyGlobal('iteration', () => input.info.iteration);
  lazyGlobal('request', () => legacyRequest(input));
  lazyGlobal('postman', () => createPostman({ pm, environment, globals }));

  lazyGlobal('_', () => modules.loadVendor('lodash3'));
  lazyGlobal('CryptoJS', () => modules.loadVendor('crypto-js'));
  lazyGlobal('tv4', () => modules.loadVendor('tv4'));
  lazyGlobal('Backbone', () => modules.loadVendor('backbone'));
  lazyGlobal('cheerio', () => modules.loadVendor('cheerio'));
  lazyGlobal('xml2Json', () => (text) => xml2Json(modules, text));

  // The old built-in snippet "Response body: Contains string" is `responseBody.has('...')`.
  Object.defineProperty(String.prototype, 'has', {
    value(wanted) {
      return wanted instanceof RegExp ? this.search(wanted) >= 0 : this.includes(wanted);
    },
    writable: true,
    configurable: true,
  });

  sugar.install(modules);

  if (input.info.eventName !== 'test') return;
  lazyGlobal('responseBody', () => pm.response.text());
  lazyGlobal('responseCode', () => pm.response.details() ?? {});
  lazyGlobal('responseHeaders', () => pm.response.headers.toObject(false, true, false));
  lazyGlobal('responseCookies', () => pm.cookies);
  lazyGlobal('responseTime', () => pm.response.responseTime);
}

function xml2Json(modules, text) {
  let out;
  // Broken XML returns undefined: old scripts check the result instead of using try/catch.
  modules.loadVendor('xml2js').parseString(text, { explicitArray: false, async: false, trim: true, mergeAttrs: false }, (error, result) => {
    if (!error) out = result;
  });
  return out;
}

function createPostman({ pm, environment, globals }) {
  // The old functions store strings, except false and 0: the string "false" is truthy in a condition.
  const text = (value) => value && String(value);
  const scopeFunctions = (scope, copy) => ({
    set(key, value) {
      copy[key] = text(value);
      scope().set(key, text(value));
    },
    get: (key) => scope().get(key),
    clear(key) {
      delete copy[key];
      scope().unset(key);
    },
    clearAll() {
      for (const key of Object.keys(copy)) delete copy[key];
      scope().clear();
    },
  });
  const env = scopeFunctions(() => pm.environment, environment);
  const all = scopeFunctions(() => pm.globals, globals);
  return {
    setEnvironmentVariable: env.set,
    getEnvironmentVariable: env.get,
    clearEnvironmentVariable: env.clear,
    clearEnvironmentVariables: env.clearAll,
    setGlobalVariable: all.set,
    getGlobalVariable: all.get,
    clearGlobalVariable: all.clear,
    clearGlobalVariables: all.clearAll,
    setNextRequest: (name) => pm.execution.setNextRequest(name),
    getResponseHeader: (name) => pm.response?.headers.get(name),
    getResponseCookie: (name) => pm.cookies.one(name),
  };
}

module.exports = { install };
