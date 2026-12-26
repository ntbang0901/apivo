// Gom kết quả của script thành JSON cho Rust. Phần nào script không đụng tới thì bỏ trống, để giữ nguyên bản gốc.
const { encode } = require('#inspect');
const { plain } = require('#sdk/property');
const { urlJson, headerList, headerJson, bodyJson } = require('#requests');

const PARTS = ['url', 'method', 'header', 'body', 'auth'];

function requestParts(request, typed) {
  // Gán `pm.request.header` thì thay cả danh sách, dù danh sách đang dùng nằm ở `headers`.
  const headers = headerList(Object.hasOwn(request, 'header') ? request.header : request.headers);
  const known = typed ?? new Set(headers);
  const out = {
    url: request.url ? urlJson(request.url) : '',
    method: request.method ? String(request.method).toUpperCase() : 'GET',
    header: headerJson(headers, known),
    body: bodyJson(request.body),
    auth: request.auth ? plain(request.auth) : undefined,
  };
  for (const part of PARTS) out[part] = JSON.stringify(out[part]);
  return { ...out, typed: known };
}

// Phần nào ra undefined thì request giữ giá trị cũ. Như Postman, chỉ `body` gán undefined và `auth` gán rỗng là vậy;
// các phần khác gán rỗng thì mất giá trị cũ.
function changedRequest(state, original) {
  if (!state.request) return undefined;
  const before = state.requestBefore;
  const after = requestParts(state.request, before.typed);
  const changed = PARTS.filter((part) => after[part] !== undefined && after[part] !== before[part]);
  if (!changed.length) return undefined;
  const out = typeof original === 'string' ? { url: original } : { ...original };
  for (const part of changed) out[part] = JSON.parse(after[part]);
  return out;
}

// Bên đọc JSON ở phía Rust từ chối cả kết quả khi có giá trị lồng quá 128 cấp.
const MAX_DEPTH = 100;

function isDeeperThan(depth, value) {
  if (value === null || typeof value !== 'object') return false;
  return depth === 0 || Object.values(value).some((inner) => isDeeperThan(depth - 1, inner));
}

function jsonValue(value) {
  if (value === undefined || typeof value === 'function') return null;
  try {
    const plainValue = JSON.parse(JSON.stringify(value) ?? 'null');
    if (!isDeeperThan(MAX_DEPTH, plainValue)) return plainValue;
  } catch {
    // Có BigInt hay object trỏ vòng.
  }
  // Bản đọc được còn hơn mất cả lần chạy.
  return encode(value, { values: Infinity, text: Infinity });
}

// Chỉ những tên mà script đã set, unset hay clear. Phần sửa trực tiếp trên object lấy ra thì Postman cũng bỏ.
function changedScopes(scopes) {
  const out = {};
  for (const [name, scope] of scopes.made) {
    if (name === 'data' || !scope.changed.size) continue;
    const left = new Map([...scope.changed].map((key) => [key, []]));
    for (const variable of scope.values.members) {
      if (!variable.disabled) left.get(String(variable.key))?.push(savedVariable(name, variable));
    }
    out[name] = [...left];
  }
  return out;
}

function savedVariable(scope, variable) {
  const key = String(variable.key);
  // Biến cục bộ không ra khỏi request này, nên undefined vẫn là undefined ở script sau.
  if (scope === 'local' && variable.value === undefined) return { key, value: '', type: 'undefined' };
  return { key, value: jsonValue(valueToSave(scope, variable)) };
}

const valueToSave = (scope, variable) => (scope === 'collection' ? typedValue(variable) : variable.value);

// Kiểu của biến collection còn nguyên ở script sau, nên Postman lưu giá trị theo kiểu đó.
function typedValue({ type, value }) {
  if (type === 'string') return String(value ?? null);
  if (type === 'number') return Number(value) || 0;
  if (type === 'boolean') return Boolean(value);
  if (type === 'array' || type === 'object') return typeof value === 'string' ? value : JSON.stringify(value ?? null);
  return value;
}

module.exports = { requestParts, changedRequest, changedScopes, valueToSave, isDeeperThan, MAX_DEPTH };
