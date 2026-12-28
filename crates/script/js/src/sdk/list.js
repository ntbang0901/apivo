const { PropertyBase, plain } = require('#sdk/property');

const fold = (key) => (typeof key === 'string' ? key.toLowerCase() : key);

// An ordered list, looked up by key. The item type decides which key, whether case matters and whether keys may
// repeat.
class PostmanPropertyList extends PropertyBase {
  static propertyName = 'propertyList';

  constructor(Type, parent, populate) {
    super();
    this.setParent(parent);
    this.members = [];
    // Non-enumerable, so chai prints and compares lists by their items only.
    for (const [key, value] of Object.entries({
      Type,
      indexKey: Type?.indexKey ?? 'id',
      ignoreCase: Type?.ignoreCase ?? false,
      multi: Type?.multi ?? false,
    })) {
      Object.defineProperty(this, key, { value, writable: true, configurable: true });
    }
    if (populate !== undefined && populate !== null) this.populate(populate);
  }

  get reference() {
    const out = {};
    for (const item of this.members) {
      const key = this.keyOf(item);
      if (this.multi && Object.hasOwn(out, key)) out[key] = [out[key]].flat().concat(item);
      else out[key] = item;
    }
    return out;
  }

  keyOf(item) {
    const key = item?.[this.indexKey];
    return this.ignoreCase ? fold(key) : key;
  }

  same(key) {
    const wanted = this.ignoreCase ? fold(key) : key;
    return (item) => this.keyOf(item) === wanted;
  }

  make(item) {
    const made = this.Type && !(item instanceof this.Type) ? new this.Type(item) : item;
    made?.setParent?.(this);
    return made;
  }

  place(item, at) {
    if (item === undefined || item === null) return;
    this.members.splice(at, 0, this.make(item));
  }

  locate(where) {
    const at = typeof where === 'string' ? this.members.findLastIndex(this.same(where)) : this.members.indexOf(where);
    return at;
  }

  // Without the anchor `insert` appends at the end and `insertAfter` at the start. A numeric position only understands 0.
  insert(item, before) {
    const at = before === 0 ? 0 : this.locate(before);
    this.place(item, at < 0 ? this.members.length : at);
  }

  insertAfter(item, after) {
    this.place(item, this.locate(after) + 1);
  }

  append(item) {
    this.place(item, this.members.length);
  }

  prepend(item) {
    this.place(item, 0);
  }

  add(item) {
    this.append(item);
  }

  // true when added, false when an existing one was changed, null when there was nothing to do.
  upsert(item) {
    if (item === undefined || item === null) return null;
    const made = this.make(item);
    const found = this.members.findLast(this.same(made[this.indexKey]));
    if (!found) {
      this.members.push(made);
      return true;
    }
    if (typeof found.update === 'function') found.update(item);
    else this.members[this.members.indexOf(found)] = made;
    return false;
  }

  remove(which, context) {
    if (which === undefined || which === null) return;
    let match = (item) => item === which;
    if (typeof which === 'string') match = this.same(which);
    else if (typeof which === 'function') match = context ? which.bind(context) : which;
    this.members = this.members.filter((item) => !match(item));
  }

  clear() {
    this.members = [];
  }

  populate(items) {
    let source = items;
    if (typeof source === 'string') source = this.Type?.parse ? this.Type.parse(source) : [];
    else if (PostmanPropertyList.isPropertyList(source)) source = source.members;
    else if (!Array.isArray(source)) {
      source = Object.entries(source ?? {}).map(([key, value]) => ({ [this.indexKey]: key, value }));
    }
    for (const item of source) this.append(item);
  }

  repopulate(items) {
    this.clear();
    this.populate(items);
  }

  assimilate(source, prune) {
    const items = PostmanPropertyList.isPropertyList(source) ? source.members : source;
    if (!Array.isArray(items)) return;
    for (const item of items) this.upsert(item);
    if (!prune) return;
    const keep = new Set(items.map((item) => this.keyOf(item)));
    this.members = this.members.filter((item) => keep.has(this.keyOf(item)));
  }

  all() {
    return [...this.members];
  }

  one(key) {
    return this.members.findLast(this.same(key));
  }

  get(key) {
    const found = this.one(key);
    return found?.valueOf();
  }

  each(visit, context) {
    this.members.forEach(context ? visit.bind(context) : visit);
  }

  filter(rule, context) {
    return this.members.filter(matcher(rule), context);
  }

  find(rule, context) {
    return this.members.find(matcher(rule), context);
  }

  map(change, context) {
    return this.members.map(change, context);
  }

  reduce(combine, start, context) {
    return this.members.reduce(context ? combine.bind(context) : combine, start);
  }

  count() {
    return this.members.length;
  }

  idx(at) {
    return this.members[at];
  }

  indexOf(item) {
    return this.locate(item);
  }

  has(item, value) {
    const wanted = typeof item === 'string' ? this.same(item) : (member) => member === item;
    const found = this.members.filter(wanted);
    if (arguments.length < 2) return found.length > 0;
    return found.some((member) => member.valueOf() === value);
  }

  eachParent(visit, context) {
    for (let at = this.parent(); at; at = at.parent?.()) visit.call(context ?? this, at, this);
  }

  valueToShow(item) {
    const value = item.valueOf();
    return value === undefined || value === null || value === item ? '' : value;
  }

  toObject(skipDisabled, caseSensitive, multiValue) {
    const out = {};
    for (const item of this.members) {
      if (skipDisabled && item.disabled) continue;
      const raw = item[this.indexKey];
      if (raw === undefined || raw === null) continue;
      const key = this.ignoreCase && !caseSensitive ? fold(raw) : raw;
      const shown = this.valueToShow(item);
      if (Object.hasOwn(out, key) && (multiValue ?? this.multi)) out[key] = [out[key]].flat().concat(shown);
      else out[key] = shown;
    }
    return out;
  }

  toString() {
    if (this.Type?.unparse) return this.Type.unparse(this);
    return this.constructor ? this.members.map(String).join() : '';
  }

  toJSON() {
    return this.members.map(plain);
  }

  [Symbol.iterator]() {
    return this.members[Symbol.iterator]();
  }

  static isPropertyList(value) {
    return value instanceof PostmanPropertyList;
  }
}

function matcher(rule) {
  if (typeof rule === 'function') return rule;
  if (typeof rule === 'string') return (item) => item?.[rule];
  return (item) => Object.entries(rule ?? {}).every(([key, value]) => item?.[key] === value);
}

module.exports = { PostmanPropertyList };
