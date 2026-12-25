// Thay {{biến}} trong chuỗi, object và mảng.
const PATTERN = /\{\{([^{}]*?)\}\}/g;
// Biến trỏ vòng tròn vào nhau thì dừng ở đây thay vì chạy mãi.
const MAX_PASSES = 20;

let dynamic = () => undefined;

// Object ra JSON, vì "[object Object]" không dùng được vào việc gì.
function text(value) {
  if (typeof value === 'function') return text(value());
  const shown = String(value);
  return typeof value === 'object' && shown.includes('[object Object]') ? JSON.stringify(value) : shown;
}

function replaceText(input, find) {
  if (typeof input !== 'string') return input;
  let current = input;
  for (let pass = 0; pass < MAX_PASSES && current.includes('{{'); pass += 1) {
    let changed = false;
    current = current.replace(PATTERN, (whole, name) => {
      const own = find(name);
      const value = own === undefined && name[0] === '$' ? dynamic(name) : own;
      if (value === undefined) return whole;
      changed = true;
      return text(value);
    });
    if (!changed) break;
  }
  return current;
}

function replaceDeep(value, find, seen = new Map()) {
  if (typeof value === 'string') return replaceText(value, find);
  if (value === null || typeof value !== 'object') return value;
  if (seen.has(value)) return seen.get(value);
  if (Array.isArray(value)) {
    const out = [];
    seen.set(value, out);
    for (const item of value) out.push(replaceDeep(item, find, seen));
    return out;
  }
  const out = {};
  seen.set(value, out);
  for (const key of Object.keys(value)) out[key] = replaceDeep(value[key], find, seen);
  return out;
}

module.exports = {
  replaceText,
  replaceDeep,
  setDynamic(lookup) {
    dynamic = lookup;
  },
};
