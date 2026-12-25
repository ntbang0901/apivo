const { PostmanProperty } = require('#sdk/property');
const { PostmanVariableList } = require('#sdk/variable');
const { PostmanPropertyList } = require('#sdk/list');

const NOAUTH = 'noauth';

class PostmanRequestAuth extends PostmanProperty {
  static propertyName = 'requestAuth';

  constructor(options, parent) {
    super(options);
    this.setParent(parent);
    this.type = undefined;
    for (const [key, value] of Object.entries(options ?? {})) if (isScheme(key, value)) this.update(value, key);
    if (options?.type) this.use(options.type);
  }

  update(params, type = this.type) {
    if (!type || type === NOAUTH) return;
    const list = this[type];
    if (list && typeof list.assimilate === 'function') {
      list.assimilate(PostmanPropertyList.isPropertyList(params) || Array.isArray(params) ? params : asList(params));
      return;
    }
    this[type] = new PostmanVariableList(this, params);
  }

  use(type, params) {
    this.type = type;
    if (params) this.update(params, type);
    else if (type && type !== NOAUTH && !this[type]) this[type] = new PostmanVariableList(this);
  }

  parameters() {
    return this[this.type];
  }

  current() {
    throw new Error('`Request#current` has been discontinued, use `Request#parameters` instead.');
  }

  clear(type = this.type) {
    if (type !== 'type') delete this[type];
  }

  static isValidType(type) {
    return typeof type === 'string' && type !== 'type';
  }
}

function asList(params) {
  return Object.entries(params ?? {}).map(([key, value]) => ({ key, value }));
}

function isScheme(key, value) {
  if (['type', 'id', 'name', 'description', 'disabled'].includes(key) || key[0] === '_') return false;
  return PostmanPropertyList.isPropertyList(value) || (value !== null && typeof value === 'object');
}

module.exports = { PostmanRequestAuth };
