const { PostmanProperty } = require('#sdk/property');
const { PostmanPropertyList } = require('#sdk/list');
const { replaceText, replaceDeep } = require('#substitute');

const casts = {
  string: String,
  number: Number,
  // The text "false" becomes true as well.
  boolean: Boolean,
  array: (value) => only(Array.isArray, fromJson(value)),
  object: (value) => only((it) => it !== null && typeof it === 'object' && !Array.isArray(it), fromJson(value)),
};

// A value of the wrong type counts as no value.
function only(fits, value) {
  return fits(value) ? value : undefined;
}

function fromJson(value) {
  if (typeof value !== 'string') return value;
  try {
    return JSON.parse(value);
  } catch {
    return undefined;
  }
}

class PostmanVariable extends PostmanProperty {
  static propertyName = 'variable';
  static indexKey = 'key';

  constructor(options) {
    super(options);
    const source = options !== null && typeof options === 'object' ? options : {};
    this.type = source.type || 'any';
    this.value = undefined;
    this.key = undefined;
    // The "json" type only says how to read the value when loaded; after that the variable is "any".
    if (this.type === 'json') {
      source.value = fromJson(source.value);
      this.type = 'any';
    }
    this.update(source);
  }

  update(options) {
    if (options === null || typeof options !== 'object') return;
    if (options.key !== undefined) this.key = options.key;
    if (options.type) this.type = options.type;
    if ('value' in options) this.set(options.value);
    if (options.disabled !== undefined) this.disabled = Boolean(options.disabled);
  }

  get() {
    const value = typeof this.value === 'function' ? this.value() : this.value;
    const cast = Object.hasOwn(casts, this.type) ? casts[this.type] : undefined;
    return cast ? cast(value) : value;
  }

  set(value) {
    this.value = value;
  }

  valueOf() {
    return this.get();
  }

  toString() {
    const value = this.get();
    return value === undefined || value === null ? '' : String(value);
  }

  valueType(type) {
    if (type) this.type = type;
    return this.type;
  }

  static isVariable(value) {
    return value instanceof PostmanVariable;
  }
}

class PostmanVariableList extends PostmanPropertyList {
  constructor(parent, variables) {
    super(PostmanVariable, parent, variables);
  }

  // An empty variable stays undefined or null, not an empty string like headers and parameters.
  valueToShow(variable) {
    return variable.valueOf();
  }

  replace(text, overrides) {
    return replaceText(text, this.lookup(overrides));
  }

  substitute(value, overrides) {
    return replaceDeep(value, this.lookup(overrides));
  }

  lookup(overrides) {
    const others = [overrides ?? []].flat();
    return (name) => {
      const own = this.oneNormalizedVariable(name)?.get();
      if (own !== undefined) return own;
      for (const other of others) {
        const value = typeof other?.get === 'function' ? other.get(name) : other?.[name];
        if (value !== undefined) return value;
      }
      return undefined;
    };
  }

  oneNormalizedVariable(name) {
    return this.members.findLast((variable) => variable.key === name && !variable.disabled);
  }

  syncFromObject(source, prune) {
    for (const [key, value] of Object.entries(source ?? {})) this.upsert({ key, value });
    if (prune) this.members = this.members.filter((variable) => Object.hasOwn(source, variable.key));
  }

  syncToObject(target) {
    return Object.assign(target ?? {}, this.toObject());
  }

  static isVariableList(value) {
    return value instanceof PostmanVariableList;
  }
}

module.exports = { PostmanVariable, PostmanVariableList };
