const { PostmanProperty } = require('#sdk/property');
const { PostmanVariable, PostmanVariableList } = require('#sdk/variable');
const { PostmanPropertyList } = require('#sdk/list');
const { replaceText, replaceDeep } = require('#substitute');
const { uuid } = require('#random');

// Một phạm vi biến. `layers` là các phạm vi thấp hơn, chỉ để đọc: ghi thì luôn ghi vào chính nó.
class PostmanVariableScope extends PostmanProperty {
  static propertyName = 'variableScope';

  constructor(options, layers) {
    const source = Array.isArray(options) || PostmanPropertyList.isPropertyList(options) ? { values: options } : options;
    super(source);
    this.id ??= uuid();
    this.values = new PostmanVariableList(this, source?.values);
    Object.defineProperty(this, 'layers', { value: [layers ?? []].flat(), writable: true });
  }

  variable(key) {
    for (const scope of [this, ...this.layers]) {
      const found = scope.values.members.findLast((item) => item.key === String(key) && !item.disabled);
      if (found) return found;
    }
    return undefined;
  }

  get(key) {
    return key === undefined ? undefined : this.variable(key)?.get();
  }

  has(key) {
    return this.variable(key) !== undefined;
  }

  set(key, value, type) {
    const name = String(key);
    let target = this.values.members.findLast((item) => item.key === name && !item.disabled);
    if (!target) {
      target = new PostmanVariable({ key: name });
      this.values.add(target);
    }
    if (type) target.type = type;
    target.set(value);
    // Có kiểu thì lưu luôn giá trị đã đổi kiểu, giống Postman.
    if (type && typeof value !== 'function') target.set(target.get());
  }

  unset(key) {
    const name = String(key);
    this.values.members = this.values.members.filter((item) => item.key !== name);
  }

  clear() {
    this.values.clear();
  }

  addLayer(scope) {
    this.layers.push(scope);
  }

  replaceIn(value) {
    const find = (name) => this.get(name);
    return typeof value === 'string' ? replaceText(value, find) : replaceDeep(value, find);
  }

  // Phạm vi hẹp ghi đè phạm vi rộng nên phải đi từ rộng tới hẹp.
  toObject() {
    const out = {};
    for (const scope of [...this.layers].reverse()) scope.values.syncToObject(out);
    return this.values.syncToObject(out);
  }

  syncVariablesFrom(source, _track, prune) {
    this.values.syncFromObject(source, prune);
  }

  syncVariablesTo(target) {
    return this.values.syncToObject(target);
  }

  toJSON() {
    const out = { id: this.id, values: this.values.toJSON() };
    if (this.name !== undefined) out.name = this.name;
    return out;
  }

  static isVariableScope(value) {
    return value instanceof PostmanVariableScope;
  }
}

module.exports = { PostmanVariableScope, PostmanVariable };
