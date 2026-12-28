// The shared part of the mock: routing, body checks, paging and data kept with pm.state.
// Generating the mock again rewrites this file.
const Ajv = require('ajv');

const ajv = new Ajv({ allErrors: true, unknownFormats: 'ignore' });
const PAGING = ['page', 'limit', 'per_page', 'pageSize', 'offset'];
const TOTALS = ['total', 'count', 'totalCount', 'total_count', 'totalItems'];

const failure = (status, name, message, details) => ({ status, body: { error: { name, message, details } } });
const notFound = (message) => failure(404, 'mockRequestNotFoundError', message);
const isObject = (value) => value !== null && typeof value === 'object' && !Array.isArray(value);

// Strings containing `{{…}}`, such as `{{$randomEmail}}`, are filled in when answering.
function fill(value) {
  if (typeof value === 'string') return value.includes('{{') ? pm.variables.replaceIn(value) : value;
  if (Array.isArray(value)) return value.map(fill);
  if (!isObject(value)) return value;
  return Object.fromEntries(Object.entries(value).map(([key, one]) => [key, fill(one)]));
}

function decoded(part) {
  try {
    return decodeURIComponent(part);
  } catch {
    return part;
  }
}

function match(pattern, parts) {
  const wanted = pattern.split('/').filter(Boolean);
  if (wanted.length !== parts.length) return null;
  const params = {};
  for (const [at, want] of wanted.entries()) {
    if (want.startsWith(':')) params[want.slice(1)] = parts[at];
    else if (want !== parts[at]) return null;
  }
  return params;
}

// Literal addresses are tried before addresses with `:name`.
const rank = (pattern) => pattern.split('/').map((part) => (part.startsWith(':') ? '1' : '0')).join('');

function router(routes) {
  const sorted = [...routes].sort((a, b) => rank(a[1]).localeCompare(rank(b[1])));
  return (req, res) => {
    const parts = req.url.split('?')[0].split('/').filter(Boolean).map(decoded);
    if (req.method === 'POST' && parts.join('/') === '__mock/reset') {
      return pm.state.clear().then(() => ({ body: { reset: true } }));
    }
    for (const [method, pattern, handle] of sorted) {
      const params = method === req.method && match(pattern, parts);
      if (params) return handle(req, params, res);
    }
    return notFound(`no address matches ${req.method} ${req.url}`);
  };
}

// `author` and headers the client adds by itself, such as `Postman-Token`, are not a login.
const CREDENTIAL = /^(?!postman-token$).*(?:auth(?!ors?(?![a-z]))|token|api[-_]?key)/i;

// Any credentials are accepted; with none at all the answer is 401.
function secured(handle, keys = []) {
  const known = new Set(keys.map((name) => name.toLowerCase()));
  return (req, params, res) => {
    const cookies = String(req.headers.cookie ?? '').split(';').map((one) => one.trim());
    const hasCookie = cookies.some((one) => one && !one.startsWith('pm_mock_session='));
    const names = [...Object.keys(req.headers), ...Object.keys(req.query)];
    const isKey = (name) => CREDENTIAL.test(name) || known.has(name.toLowerCase());
    if (!hasCookie && !names.some(isKey)) {
      return failure(401, 'unauthorized', 'credentials are missing');
    }
    return handle(req, params, res);
  };
}

function reply(status, body, type) {
  return () => ({ status, headers: type ? { 'Content-Type': type } : {}, body: fill(body) });
}

// PATCH only sends what changes, so no field is required.
function relaxed(schema) {
  if (!isObject(schema)) return schema;
  const { required, allOf, anyOf, oneOf, ...rest } = schema;
  if (allOf) rest.allOf = allOf.map(relaxed);
  if (anyOf || oneOf) rest.anyOf = (anyOf || oneOf).map(relaxed);
  return rest;
}

const SAYS = {
  required: () => 'is required',
  additionalProperties: () => 'is not allowed',
  type: (params) => `must be ${params.type}`,
  enum: (params) => `must be one of: ${params.allowedValues.join(', ')}`,
};

function wrong(error) {
  const path = error.dataPath.replace(/^\./, '');
  const more = error.params.missingProperty ?? error.params.additionalProperty;
  const name = more === undefined ? '' : String(more).replace(/^\./, '');
  const field = [path, name].filter(Boolean).join('.') || 'body';
  return { field, message: SAYS[error.keyword]?.(error.params) ?? error.message };
}

// Returns the refusal when the body is wrong, otherwise `undefined`.
function checker(schema, status) {
  const validate = schema && ajv.compile(schema);
  return (req) => {
    let details;
    if (typeof req.body === 'string') details = [{ field: 'body', message: 'cannot be read as JSON' }];
    else if (validate && !validate(req.body)) details = validate.errors.map(wrong);
    else if (!validate && !isObject(req.body)) details = [{ field: 'body', message: 'must be a JSON object' }];
    else return undefined;
    const lines = [...new Set(details.map((one) => `${one.field} ${one.message}`))];
    return failure(status, 'validationError', `invalid body: ${lines.join('; ')}`, details);
  };
}

function paged(items, query) {
  const filters = Object.entries(query).filter(
    ([name]) => !PAGING.includes(name) && items.some((item) => isObject(item) && Object.hasOwn(item, name)),
  );
  const found = items.filter((item) => filters.every(([name, value]) => [value].flat().includes(String(item[name]))));
  const asked = Math.max(Number(query.limit ?? query.per_page ?? query.pageSize), 0) || (query.page === undefined ? 0 : 10);
  const page = Math.max(Number(query.page) || 1, 1);
  const offset = Math.max(Number(query.offset) || (page - 1) * asked, 0);
  const shown = found.slice(offset, asked ? offset + asked : undefined);
  return { total: found.length, page, size: asked || found.length, items: shown };
}

// The wrapper of a list in an example, such as `{ data: [...], total }`, with the counts recalculated.
function counted(extra, page) {
  return Object.fromEntries(
    Object.entries(extra).map(([name, value]) => {
      if (TOTALS.includes(name)) return [name, page.total];
      if (name === 'page') return [name, page.page];
      if (PAGING.includes(name)) return [name, page.size];
      return [name, isObject(value) ? counted(value, page) : value];
    }),
  );
}

// One kind of data with create, read, update and delete. Records live in pm.state under the key `name`.
function resource(name, options) {
  const { id = 'id', key = 'id', numeric = true, seed = [], defaults = {}, list, one } = options;

  const load = async () => {
    let items = await pm.state.get(name);
    if (items === undefined) {
      items = fill(seed);
      await pm.state.set(name, items);
    }
    return items;
  };
  const save = (items) => pm.state.set(name, items);
  const wrapped = (record) => (one ? { [one]: record } : record);
  // A parent segment of the path, such as `:userId`, filters by the field of that name when the record has it.
  const under = (record, params) =>
    Object.entries(params).every(
      ([field, value]) => field === key || !Object.hasOwn(record, field) || String(record[field]) === value,
    );
  const position = (items, params) =>
    items.findIndex((record) => String(record[id]) === params[key] && under(record, params));
  const missing = (params) => notFound(`there is no ${name} with ${id} = ${params[key]}`);

  const nextId = (items) => {
    if (!numeric) return pm.variables.replaceIn('{{$guid}}');
    const next = items.reduce((most, record) => Math.max(most, Number(record[id]) || 0), 0) + 1;
    return typeof items[0]?.[id] === 'string' ? String(next) : next;
  };
  const parents = (items, params) =>
    Object.fromEntries(
      Object.entries(params).map(([field, value]) => [field, typeof items[0]?.[field] === 'number' ? Number(value) : value]),
    );

  return {
    list: () => async (req, params) => {
      const page = paged((await load()).filter((record) => under(record, params)), req.query);
      return { body: list ? { ...counted(list.extra ?? {}, page), [list.field]: page.items } : page.items };
    },
    read: () => async (req, params) => {
      const items = await load();
      const at = position(items, params);
      return at < 0 ? missing(params) : { body: wrapped(items[at]) };
    },
    create: ({ body, invalid = 400, status = 201 } = {}) => {
      const refuse = checker(body, invalid);
      return async (req, params) => {
        const refused = refuse(req);
        if (refused) return refused;
        const items = await load();
        // A natural key such as `sku` is set by the client; `id` is always set by the server.
        const given = id === 'id' ? undefined : req.body[id];
        if (given !== undefined && items.some((record) => String(record[id]) === String(given))) {
          return failure(409, 'conflict', `there is already a ${name} with ${id} = ${given}`);
        }
        const record = { ...fill(defaults), ...parents(items, params), ...req.body, [id]: given ?? nextId(items) };
        items.push(record);
        await save(items);
        return { status, body: wrapped(record) };
      };
    },
    update: ({ body, invalid = 400, partial = false } = {}) => {
      const refuse = checker(partial ? relaxed(body) : body, invalid);
      return async (req, params) => {
        const refused = refuse(req);
        if (refused) return refused;
        const items = await load();
        const at = position(items, params);
        if (at < 0) return missing(params);
        const old = items[at];
        // PUT replaces the whole record, keeping only the fields the server sets.
        const server = [...Object.keys(defaults), ...Object.keys(params)];
        const kept = partial ? old : Object.fromEntries(Object.entries(old).filter(([field]) => server.includes(field)));
        items[at] = { ...kept, ...req.body, [id]: old[id] };
        await save(items);
        return { body: wrapped(items[at]) };
      };
    },
    remove: ({ status = 204 } = {}) => async (req, params) => {
      const items = await load();
      const at = position(items, params);
      if (at < 0) return missing(params);
      const [record] = items.splice(at, 1);
      await save(items);
      return status === 204 ? { status } : { status, body: wrapped(record) };
    },
  };
}

module.exports = { router, secured, reply, resource, fill };
