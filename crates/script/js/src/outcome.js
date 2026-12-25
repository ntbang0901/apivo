// Gom kết quả của script thành JSON cho Rust. Phần nào script không đụng tới thì bỏ trống, để giữ nguyên bản gốc.
const { encode } = require('#inspect');
const { plain } = require('#sdk/property');
const { PostmanHeaderList } = require('#sdk/header');
const { urlJson, bodyJson } = require('#requests');

const PARTS = ['url', 'method', 'header', 'body', 'auth'];

function requestParts(request) {
  const { headers } = request;
  const isList = Array.isArray(headers) || PostmanHeaderList.isPropertyList(headers);
  const out = {
    url: request.url ? urlJson(request.url) : undefined,
    method: request.method ? String(request.method).toUpperCase() : undefined,
    header: headers ? plain(isList ? headers : new PostmanHeaderList(undefined, headers)) : undefined,
    body: bodyJson(request.body),
    auth: plain(request.auth),
  };
  for (const part of PARTS) out[part] = out[part] ? JSON.stringify(out[part]) : undefined;
  return out;
}

// Gán rỗng cho một phần không xóa được phần đó, giống Postman: request vẫn đi với giá trị cũ.
function changedRequest(state, original) {
  if (!state.request) return undefined;
  const after = requestParts(state.request);
  const changed = PARTS.filter((part) => after[part] !== undefined && after[part] !== state.requestBefore[part]);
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

function changedScopes(scopes, input) {
  const out = {};
  for (const [name, scope] of scopes.made) {
    const typed = (input.scopes[name]?.values ?? []).some((variable) => variable.type === 'any');
    out[name] = scope.values.members.map((variable) => {
      const item = { key: String(variable.key ?? ''), value: jsonValue(variable.value) };
      if (variable.type !== 'any' || typed) item.type = String(variable.type);
      if (variable.disabled) item.disabled = true;
      return item;
    });
  }
  return out;
}

module.exports = { requestParts, changedRequest, changedScopes, isDeeperThan, MAX_DEPTH };
