// Phần chung của mock: chọn địa chỉ, kiểm tra body, phân trang và giữ dữ liệu bằng pm.state.
// Sinh lại mock thì file này được viết lại.
const Ajv = require('ajv');

const ajv = new Ajv({ allErrors: true, unknownFormats: 'ignore' });
const PAGING = ['page', 'limit', 'per_page', 'pageSize', 'offset'];
const TOTALS = ['total', 'count', 'totalCount', 'total_count', 'totalItems'];

const failure = (status, name, message, details) => ({ status, body: { error: { name, message, details } } });
const notFound = (message) => failure(404, 'mockRequestNotFoundError', message);
const isObject = (value) => value !== null && typeof value === 'object' && !Array.isArray(value);

// Chuỗi có `{{…}}`, như `{{$randomEmail}}`, được thay lúc trả lời.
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

// Địa chỉ viết cụ thể được thử trước địa chỉ có `:tên`.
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
    return notFound(`không có địa chỉ nào khớp ${req.method} ${req.url}`);
  };
}

// `author` và header máy khách tự gắn như `Postman-Token` không phải là đăng nhập.
const CREDENTIAL = /^(?!postman-token$).*(?:auth(?!ors?(?![a-z]))|token|api[-_]?key)/i;

// Có gửi kèm thông tin xác thực gì cũng được chấp nhận, thiếu hẳn thì trả 401.
function secured(handle, keys = []) {
  const known = new Set(keys.map((name) => name.toLowerCase()));
  return (req, params, res) => {
    const cookies = String(req.headers.cookie ?? '').split(';').map((one) => one.trim());
    const hasCookie = cookies.some((one) => one && !one.startsWith('pm_mock_session='));
    const names = [...Object.keys(req.headers), ...Object.keys(req.query)];
    const isKey = (name) => CREDENTIAL.test(name) || known.has(name.toLowerCase());
    if (!hasCookie && !names.some(isKey)) {
      return failure(401, 'unauthorized', 'thiếu thông tin xác thực');
    }
    return handle(req, params, res);
  };
}

function reply(status, body, type) {
  return () => ({ status, headers: type ? { 'Content-Type': type } : {}, body: fill(body) });
}

// PATCH chỉ gửi phần cần đổi, nên không trường nào bắt buộc.
function relaxed(schema) {
  if (!isObject(schema)) return schema;
  const { required, allOf, anyOf, oneOf, ...rest } = schema;
  if (allOf) rest.allOf = allOf.map(relaxed);
  if (anyOf || oneOf) rest.anyOf = (anyOf || oneOf).map(relaxed);
  return rest;
}

const SAYS = {
  required: () => 'bắt buộc phải có',
  additionalProperties: () => 'không được phép',
  type: (params) => `phải là ${params.type}`,
  enum: (params) => `phải là một trong: ${params.allowedValues.join(', ')}`,
};

function wrong(error) {
  const path = error.dataPath.replace(/^\./, '');
  const more = error.params.missingProperty ?? error.params.additionalProperty;
  const name = more === undefined ? '' : String(more).replace(/^\./, '');
  const field = [path, name].filter(Boolean).join('.') || 'body';
  return { field, message: SAYS[error.keyword]?.(error.params) ?? error.message };
}

// Trả câu từ chối khi body sai, không thì `undefined`.
function checker(schema, status) {
  const validate = schema && ajv.compile(schema);
  return (req) => {
    let details;
    if (typeof req.body === 'string') details = [{ field: 'body', message: 'không đọc được thành JSON' }];
    else if (validate && !validate(req.body)) details = validate.errors.map(wrong);
    else if (!validate && !isObject(req.body)) details = [{ field: 'body', message: 'phải là một object JSON' }];
    else return undefined;
    const lines = [...new Set(details.map((one) => `${one.field} ${one.message}`))];
    return failure(status, 'validationError', `body không hợp lệ: ${lines.join('; ')}`, details);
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

// Vỏ bọc của danh sách trong ví dụ, như `{ data: [...], total }`, với các số đếm tính lại.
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

// Một loại dữ liệu có thêm, đọc, sửa, xóa. Bản ghi nằm trong pm.state dưới khóa `name`.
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
  // Đoạn cha trong đường dẫn, như `:userId`, lọc theo trường cùng tên khi bản ghi có trường đó.
  const under = (record, params) =>
    Object.entries(params).every(
      ([field, value]) => field === key || !Object.hasOwn(record, field) || String(record[field]) === value,
    );
  const position = (items, params) =>
    items.findIndex((record) => String(record[id]) === params[key] && under(record, params));
  const missing = (params) => notFound(`không có ${name} với ${id} = ${params[key]}`);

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
        // Khóa tự nhiên như `sku` do client đặt; `id` thì luôn do server.
        const given = id === 'id' ? undefined : req.body[id];
        if (given !== undefined && items.some((record) => String(record[id]) === String(given))) {
          return failure(409, 'conflict', `đã có ${name} với ${id} = ${given}`);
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
        // PUT thay cả bản ghi, chỉ giữ những trường do server đặt.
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
