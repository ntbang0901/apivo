const { PostmanProperty } = require('#sdk/property');
const { PostmanVariable, PostmanVariableList } = require('#sdk/variable');
const { PostmanPropertyList } = require('#sdk/list');
const { replaceText, replaceDeep } = require('#substitute');
const { uuid } = require('#random');

const active = (scope, name) =>
  name === undefined ? undefined : scope.values.members.findLast((item) => item.key === name && !item.disabled);

// One variable scope. `layers` are the lower scopes, read only: writes always go into itself.
class PostmanVariableScope extends PostmanProperty {
  static propertyName = 'variableScope';

  constructor(options, layers) {
    const source = Array.isArray(options) || PostmanPropertyList.isPropertyList(options) ? { values: options } : options;
    super(source);
    this.id ??= uuid();
    this.values = new PostmanVariableList(this, source?.values);
    Object.defineProperty(this, 'layers', { value: [layers ?? []].flat(), writable: true });
    // Names of changed variables. Only they are saved when the script finishes.
    Object.defineProperty(this, 'changed', { value: new Set() });
    // Variables received from outside, with their value at the time.
    Object.defineProperty(this, 'received', { value: new Map() });
    this.receive(this.values.members);
  }

  receive(variables) {
    for (const variable of variables) this.received.set(variable, variable.value);
  }

  // The script has not set this variable again, nor edited it through the `values` list.
  isUntouched(variable) {
    return this.received.has(variable) && Object.is(this.received.get(variable), variable.value);
  }

  variable(key) {
    return this.locate(key)?.variable;
  }

  locate(key) {
    for (const scope of [this, ...this.layers]) {
      const variable = active(scope, String(key)) ?? active(scope, scope.former?.get(String(key)));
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
    let target = active(this, name);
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
    // Disabled variables belong to the user; scripts cannot remove them.
    this.values.members = this.values.members.filter((item) => item.key !== name || item.disabled);
    this.changed.add(name);
  }

  clear() {
    for (const { key } of this.values.members) this.changed.add(String(key));
    this.values.clear();
  }

  // Takes what another request changed and already saved, so it does not count as this script's change.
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
    // A variable that exists without a value becomes an empty string; with no variable `{{name}}` stays.
    const find = (name) => {
      const { scope, variable } = this.locate(name) ?? {};
      if (!variable) return this.named?.(name) ?? undefined;
      const value = scope.valueInRequest ? scope.valueInRequest(variable) : variable.get();
      return value === undefined ? '' : value;
    };
    return typeof value === 'string' ? replaceText(value, find) : replaceDeep(value, find);
  }

  // Narrow scopes override wide ones, so go from wide to narrow.
  toObject() {
    const out = {};
    for (const scope of [...this.layers].reverse()) scope.values.syncToObject(out);
    this.values.syncToObject(out);
    for (const { former } of [this, ...this.layers]) nameFormerly(out, former);
    return out;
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

// A former key can still be read from the object, but listing or printing it shows only the current keys.
function nameFormerly(target, former) {
  for (const [old, name] of former ?? []) {
    if (!Object.hasOwn(target, old)) Object.defineProperty(target, old, { get: () => target[name], configurable: true });
  }
}

module.exports = { nameFormerly, PostmanVariableScope, PostmanVariable };
