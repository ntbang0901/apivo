// Only what the sandbox of the exported collection format offers, because the code calling into this
// travels with the collection.

function fail(message) {
  const error = new Error(message);
  error.name = 'AssertionError';
  throw error;
}

function show(value) {
  if (isExact(value)) return value.slice(3);
  const text = JSON.stringify(value, (key, item) => (isExact(item) ? Number(item.slice(3)) : item));
  return text.length > 200 ? `${text.slice(0, 200)}…` : text;
}

// A number JavaScript cannot hold digit for digit is kept by `exact` as a string with this mark.
function isExact(value) {
  return typeof value === 'string' && value.startsWith('\u0001n:');
}

function exact(text) {
  JSON.parse(text);
  const tokens = /"[^"\\]*(?:\\.[^"\\]*)*"|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?/g;
  return JSON.parse(
    text.replace(tokens, (token) =>
      token[0] === '"' || String(Number(token)) === token ? token : `"\\u0001n:${token}"`,
    ),
  );
}

function bodyJson() {
  const text = pm.response.text().replace(/^\uFEFF/, '');
  if (!text.trim()) fail('body is empty');
  try {
    return exact(text);
  } catch (error) {
    return fail('body is not JSON');
  }
}

function kind(value) {
  if (value === null) return 'null';
  if (Array.isArray(value)) return 'array';
  return isExact(value) ? 'number' : typeof value;
}

function decimal(value) {
  const text = isExact(value) ? value.slice(3) : String(value).trim();
  return /^[+-]?(\d+(\.\d*)?|\.\d+)([eE][+-]?\d+)?$/.test(text) ? text : null;
}

// -1, 0 or 1 as when comparing two numbers; `NaN` when one side is not a number.
function order(left, right) {
  const a = decimal(left);
  const b = decimal(right);
  if (a === null || b === null) return NaN;
  if (/[eE]/.test(a + b)) return Math.sign(Number(a) - Number(b));
  const places = Math.max((a.split('.')[1] || '').length, (b.split('.')[1] || '').length);
  const scaled = (text) => {
    const [whole, part = ''] = text.split('.');
    return BigInt(whole + part.padEnd(places, '0'));
  };
  const x = scaled(a);
  const y = scaled(b);
  if (x === y) return 0;
  return x > y ? 1 : -1;
}

// The expected value is what the user typed. Written in double quotes it must be exactly that string.
function same(got, want) {
  if (want.length > 1 && want.startsWith('"') && want.endsWith('"')) {
    try {
      return got === JSON.parse(want);
    } catch (error) {
      return got === want;
    }
  }
  const type = kind(got);
  if (type === 'number') return order(got, want) === 0;
  if (type === 'string') return got === want;
  if (type === 'boolean' || type === 'null') return String(got) === want.trim();
  try {
    return like(got, exact(want), false);
  } catch (error) {
    return false;
  }
}

// `partial`: an object only needs to have the keys that are named.
function like(got, want, partial) {
  if (kind(got) !== kind(want)) return false;
  if (kind(got) === 'number') return order(got, want) === 0;
  if (Array.isArray(want)) {
    return got.length === want.length && want.every((item, at) => like(got[at], item, partial));
  }
  if (want !== null && typeof want === 'object') {
    const keys = Object.keys(want);
    if (!partial && Object.keys(got).length !== keys.length) return false;
    return keys.every((key) => Object.prototype.hasOwnProperty.call(got, key) && like(got[key], want[key], partial));
  }
  return got === want;
}

// An item matching what the user typed: an object only needs to have the keys written.
function fits(got, want) {
  if (kind(got) === 'object' && want.trim().startsWith('{')) {
    try {
      return like(got, exact(want), true);
    } catch (error) {
      return false;
    }
  }
  return same(got, want);
}

function holds(got, want) {
  if (Array.isArray(got)) return got.some((item) => fits(item, want));
  if (kind(got) === 'object') return Object.prototype.hasOwnProperty.call(got, want);
  return (isExact(got) ? got.slice(3) : String(got)).includes(want);
}

// What is checked: an empty `list` means there is nothing; `many` is a path pointing at several places.
function one(name, value) {
  return { name, many: false, list: value === undefined ? [] : [value] };
}

function statusCode() {
  return one('status code', pm.response.code);
}

function responseTime() {
  return one('time', pm.response.responseTime);
}

function bodySize() {
  return one('body size', pm.response.size().body);
}

function bodyText() {
  return one('body', pm.response.text());
}

function header(name) {
  const wanted = name.toLowerCase();
  const found = pm.response.headers.all().filter((item) => item.key.toLowerCase() === wanted);
  return one(`header ${name}`, found.length ? found.map((item) => item.value).join(', ') : undefined);
}

function cookie(name) {
  return one(`cookie ${name}`, pm.cookies.has(name) ? String(pm.cookies.get(name)) : undefined);
}

function json(name, steps) {
  let list = [bodyJson()];
  let many = false;
  const own = (value, key) => value !== null && typeof value === 'object' && Object.prototype.hasOwnProperty.call(value, key);
  const children = (value) => (value !== null && typeof value === 'object' ? Object.values(value) : []);
  for (const step of steps) {
    if (step === null) {
      many = true;
      list = list.flatMap(children);
    } else if (Array.isArray(step)) {
      many = true;
      const found = [];
      const visit = (value) => {
        if (step[0] === '*') found.push(...children(value));
        else if (!Array.isArray(value) && own(value, step[0])) found.push(value[step[0]]);
        children(value).forEach(visit);
      };
      list.forEach(visit);
      list = found;
    } else {
      list = list.flatMap((value) => {
        const key = typeof step === 'number' && step < 0 && Array.isArray(value) ? value.length + step : step;
        return own(value, key) ? [value[key]] : [];
      });
    }
  }
  return { name, many, list };
}

function markup() {
  const text = pm.response.text();
  if (!text.trim()) fail('body is empty');
  const type = String(pm.response.headers.get('content-type') || '');
  const isXml = /xml/i.test(type) ? !/html/i.test(type) : /^\s*<\?xml/.test(text);
  return { $: require('cheerio').load(text, { xmlMode: isXml }), isXml };
}

function css(selector, attribute) {
  const { $ } = markup();
  let found;
  try {
    found = $(selector).toArray();
  } catch (error) {
    fail(`cannot read CSS selector: ${selector}`);
  }
  const list = found
    .map((node) => (attribute === null ? $(node).text() : $(node).attr(attribute)))
    .filter((value) => value !== undefined);
  return { name: attribute === null ? selector : `${selector}@${attribute}`, many: true, list };
}

function xpath(path, steps, attribute) {
  const { $, isXml } = markup();
  const fold = (name) => (isXml ? name : name.toLowerCase());
  const elements = (node) => (node.children || []).filter((child) => typeof child.name === 'string');
  const named = (node, name) =>
    name === '*' || fold(node.name) === fold(name) || (!name.includes(':') && fold(node.name.split(':').pop()) === fold(name));
  const below = (node) => [node, ...elements(node).flatMap(below)];
  const meets = (node, key, value, how) => {
    const fitting = (text) => {
      if (value === undefined) return true;
      if (how === 'contains') return text.includes(value);
      return how === 'starts-with' ? text.startsWith(value) : text === value;
    };
    if (key.startsWith('@')) {
      const found = node.attribs[key.slice(1)];
      return found !== undefined && fitting(found);
    }
    if (key === '.') return fitting($(node).text());
    if (key === 'text()') {
      return node.children.some((child) => (child.type === 'text' || child.type === 'cdata') && fitting($(child).text()));
    }
    return elements(node).some((child) => named(child, key) && fitting($(child).text()));
  };
  let nodes = [$.root()[0]];
  for (const [deep, name, conditions] of steps) {
    const next = new Set();
    for (const parent of deep ? nodes.flatMap(below) : nodes) {
      let found = elements(parent).filter((node) => named(node, name));
      for (const condition of conditions) {
        if (condition === 0) found = found.slice(-1);
        else if (typeof condition === 'number') found = found.slice(condition - 1, condition);
        else found = found.filter((node) => meets(node, ...condition));
      }
      found.forEach((node) => next.add(node));
    }
    nodes = [...next];
  }
  const list = nodes
    .map((node) => (attribute === null ? $(node).text() : node.attribs[attribute]))
    .filter((value) => value !== undefined);
  return { name: path, many: true, list };
}

// Only called when the expected value comes from a variable; typed text was checked when this was written.
function numeric(want) {
  if (decimal(want) === null) fail(`expected value ${want} is not a number`);
  return want;
}

function present(found) {
  if (!found.list.length) fail(`no ${found.name}`);
}

function everyValue(found, ok) {
  present(found);
  const at = found.list.findIndex((value) => !ok(value));
  if (at >= 0) fail(`got ${show(found.list[at])}${found.many ? ` at result ${at + 1}` : ''}`);
}

function equals(found, want) {
  everyValue(found, (value) => same(value, want));
}

function notEquals(found, want) {
  everyValue(found, (value) => !same(value, want));
}

function greater(found, want) {
  everyValue(found, (value) => order(value, want) > 0);
}

function less(found, want) {
  everyValue(found, (value) => order(value, want) < 0);
}

function between(found, from, to) {
  everyValue(found, (value) => order(value, from) >= 0 && order(value, to) <= 0);
}

function contains(found, want) {
  everyValue(found, (value) => holds(value, want));
}

function notContains(found, want) {
  everyValue(found, (value) => !holds(value, want));
}

function matches(found, want) {
  const [, source, flags] = /^\/(.*)\/([a-z]*)$/s.exec(want) || [null, want, ''];
  let pattern;
  try {
    pattern = new RegExp(source, flags.replace('g', ''));
  } catch (error) {
    fail(`invalid regular expression: ${want}`);
  }
  everyValue(found, (value) => pattern.test(typeof value === 'string' && !isExact(value) ? value : show(value)));
}

function startsWith(found, want) {
  everyValue(found, (value) => typeof value === 'string' && value.startsWith(want));
}

function endsWith(found, want) {
  everyValue(found, (value) => typeof value === 'string' && value.endsWith(want));
}

function isType(found, type) {
  everyValue(found, (value) =>
    type === 'integer'
      ? kind(value) === 'number' && /^-?\d+$/.test(decimal(value))
      : kind(value) === type,
  );
}

function exists(found) {
  present(found);
}

function notExists(found) {
  if (found.list.length) fail(`found ${found.name}: ${show(found.list[0])}`);
}

function emptiness(value) {
  if (value === null || value === '') return true;
  return kind(value) !== 'number' && typeof value === 'object' && !Object.keys(value).length;
}

function isEmpty(found) {
  everyValue(found, emptiness);
}

function notEmpty(found) {
  everyValue(found, (value) => !emptiness(value));
}

// For a path pointing at several places, the length is the number of places found.
function hasLength(found, want) {
  const lengthOf = (value) => {
    if (Array.isArray(value)) return value.length;
    if (kind(value) === 'string') return [...value].length;
    return kind(value) === 'object' ? Object.keys(value).length : fail(`${show(value)} has no length`);
  };
  if (!found.many) present(found);
  const length = found.many ? found.list.length : lengthOf(found.list[0]);
  if (order(length, want) !== 0) fail(`length is ${length}`);
}

function elementsOf(found) {
  present(found);
  if (found.many) return found.list;
  return Array.isArray(found.list[0]) ? found.list[0] : found.list;
}

function every(found, want) {
  const items = elementsOf(found);
  if (!items.length) fail(`${found.name} has no items`);
  const at = items.findIndex((item) => !fits(item, want));
  if (at >= 0) fail(`item ${at + 1} is ${show(items[at])}`);
}

function some(found, want) {
  const items = elementsOf(found);
  if (!items.some((item) => fits(item, want))) fail(`no item matches, got ${show(items)}`);
}

function schema(found, text) {
  present(found);
  let wanted;
  try {
    wanted = JSON.parse(text);
  } catch (error) {
    fail('schema is not JSON');
  }
  const plain = JSON.parse(JSON.stringify(found.list[0], (key, item) => (isExact(item) ? Number(item.slice(3)) : item)));
  try {
    pm.expect(plain).to.have.jsonSchema(wanted);
  } catch (error) {
    fail(`does not match the schema: ${error.message.replace(/^[\s\S]*?errors:\s*/, '')}`);
  }
}

function skips(pattern, path) {
  if (!pattern.length) return !path.length;
  const [step, ...rest] = pattern;
  if (Array.isArray(step)) {
    return path.some((key, at) => (step[0] === '*' || key === step[0]) && skips(rest, path.slice(at + 1)));
  }
  return path.length > 0 && (step === null || step === path[0]) && skips(rest, path.slice(1));
}

// The places where `got` differs from `want`, written as sentences.
function differences(want, got, path, rules) {
  if (rules.ignored.some((pattern) => skips(pattern, path))) return [];
  const where = path.reduce((text, key) => (typeof key === 'number' ? `${text}[${key}]` : `${text}.${key}`), '$');
  const type = kind(want);
  if (type !== kind(got)) return [`${where} got ${show(got)}`];
  if (type === 'number') return order(got, want) === 0 ? [] : [`${where} got ${show(got)}`];
  if (type === 'array') return listDifferences(want, got, path, rules, where);
  if (type !== 'object') return got === want ? [] : [`${where} got ${show(got)}`];
  const found = [];
  const has = (value, key) => Object.prototype.hasOwnProperty.call(value, key);
  const skipped = (key) => rules.ignored.some((pattern) => skips(pattern, [...path, key]));
  for (const key of Object.keys(want)) {
    if (has(got, key)) found.push(...differences(want[key], got[key], [...path, key], rules));
    else if (!skipped(key)) found.push(`missing ${where}.${key}`);
  }
  for (const key of Object.keys(got)) if (!has(want, key) && !skipped(key)) found.push(`unexpected ${where}.${key}`);
  if (rules.keyOrder) {
    const shared = (keys, other) => keys.filter((key) => has(other, key)).join();
    if (shared(Object.keys(want), got) !== shared(Object.keys(got), want)) found.push(`${where} has its keys in another order`);
  }
  return found;
}

function listDifferences(want, got, path, rules, where) {
  const keyed = (list) => rules.key && list.every((item) => kind(item) === 'object' && rules.key in item);
  const found = [];
  if (keyed(want) && keyed(got)) {
    const left = [...got];
    want.forEach((item, at) => {
      const match = left.findIndex((other) => show(other[rules.key]) === show(item[rules.key]));
      if (match < 0) found.push(`missing ${where}[${at}]`);
      else found.push(...differences(item, left.splice(match, 1)[0], [...path, at], rules));
    });
    if (left.length) found.push(`${where} has ${left.length} extra ${left.length === 1 ? 'item' : 'items'}`);
    return found;
  }
  if (got.length !== want.length) return [`${where} has ${got.length} ${got.length === 1 ? 'item' : 'items'} instead of ${want.length}`];
  if (rules.anyOrder) {
    const left = [...got];
    want.forEach((item, at) => {
      const match = left.findIndex((other) => !differences(item, other, [...path, at], rules).length);
      if (match < 0) found.push(`missing ${where}[${at}]`);
      else left.splice(match, 1);
    });
    return found;
  }
  return want.flatMap((item, at) => differences(item, got[at], [...path, at], rules));
}

function likeExample(status, body, rules) {
  const found = [];
  if (status && pm.response.code !== status) found.push(`status ${pm.response.code} instead of ${status}`);
  let want;
  try {
    want = exact(body);
  } catch (error) {
    const same = rules.ignored.some((pattern) => !pattern.length) || pm.response.text() === body;
    if (!same) found.push('body differs from the example');
  }
  if (want !== undefined) found.push(...differences(want, bodyJson(), [], rules));
  if (found.length) fail(found.slice(0, 5).join('; ') + (found.length > 5 ? `; and ${found.length - 5} more` : ''));
}
