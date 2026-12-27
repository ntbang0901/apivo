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
    // Tên các biến đã đổi. Chỉ chúng mới được lưu lại khi script xong.
    Object.defineProperty(this, 'changed', { value: new Set() });
    // Biến nhận từ bên ngoài, kèm giá trị lúc nhận.
    Object.defineProperty(this, 'received', { value: new Map() });
    this.receive(this.values.members);
  }

  receive(variables) {
    for (const variable of variables) this.received.set(variable, variable.value);
  }

  // Script chưa đặt lại biến này, cũng chưa sửa nó qua danh sách `values`.
  isUntouched(variable) {
    return this.received.has(variable) && Object.is(this.received.get(variable), variable.value);
  }

  variable(key) {
    return this.locate(key)?.variable;
  }

  locate(key) {
    for (const scope of [this, ...this.layers]) {
      const variable = scope.values.members.findLast((item) => item.key === String(key) && !item.disabled);
      if (variable) return { scope, variable };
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
    if (type) target.type = type === 'json' ? 'any' : type;
    target.set(value);
    this.received.delete(target);
    this.changed.add(name);
    this.onSet?.(target);
  }

  unset(key) {
    const name = String(key);
    // Biến bị tắt là của người dùng, script không xóa được.
    this.values.members = this.values.members.filter((item) => item.key !== name || item.disabled);
    this.changed.add(name);
  }

  clear() {
    for (const { key } of this.values.members) this.changed.add(String(key));
    this.values.clear();
  }

  // Nhận phần mà một request khác đã đổi và đã lưu, nên không tính là script này đổi.
  adopt(key, variables) {
    const members = this.values.members.filter((item) => item.key !== key || item.disabled);
    const added = variables.map((variable) => new PostmanVariable(variable));
    this.values.members = members.concat(added);
    this.receive(added);
  }

  addLayer(scope) {
    this.layers.push(scope);
  }

  replaceIn(value) {
    // Biến có đó mà chưa có giá trị thì thành chuỗi rỗng; không có biến thì giữ nguyên `{{tên}}`.
    const find = (name) => {
      const { scope, variable } = this.locate(name) ?? {};
      if (!variable) return this.named?.(name) ?? undefined;
      const value = scope.valueInRequest ? scope.valueInRequest(variable) : variable.get();
      return value === undefined ? '' : value;
    };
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
