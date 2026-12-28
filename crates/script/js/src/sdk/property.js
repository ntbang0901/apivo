// The common base of every `postman-collection` object: keeps the parent links and how to turn into JSON.
const parents = new WeakMap();

class PropertyBase {
  static propertyName = 'property';

  parent() {
    return parents.get(this);
  }

  setParent(parent) {
    // Kept outside the object: otherwise deep comparison and chai messages would walk up to the parent.
    parents.set(this, parent);
  }

  forEachParent(options, visit) {
    const run = typeof options === 'function' ? options : visit;
    const withRoot = typeof options === 'object' && options?.withRoot;
    for (let at = this.parent(); at && (at.parent?.() || withRoot); at = at.parent?.()) run(at);
  }

  findInParents(name, accept) {
    const owner = this.findParentContaining(name, accept);
    return owner ? owner[name] : undefined;
  }

  findParentContaining(name, accept) {
    for (let at = this; at; at = at.parent?.()) {
      if (at[name] !== undefined && (!accept || accept.call(at, at))) return at;
    }
    return undefined;
  }

  meta() {
    return {};
  }

  toJSON() {
    const out = {};
    for (const key of Object.keys(this)) {
      // `to` is the entry to the assertions of pm.response and pm.request, not data.
      if (key[0] === '_' || key === 'to' || this[key] === undefined) continue;
      out[jsonNames[key] ?? key] = plain(this[key]);
    }
    return out;
  }
}

// Property names at run time differ from the key names in the collection file.
const jsonNames = {
  headers: 'header',
  variables: 'variable',
  cookies: 'cookie',
  items: 'item',
  events: 'event',
  responses: 'response',
};

function plain(value) {
  if (value === null || typeof value !== 'object') return value;
  if (typeof value.toJSON === 'function') return value.toJSON();
  if (Array.isArray(value)) return value.map(plain);
  if (Object.getPrototypeOf(value) !== Object.prototype) return value;
  return Object.fromEntries(Object.entries(value).map(([key, inner]) => [key, plain(inner)]));
}

class PostmanPropertyDescription {
  constructor(options) {
    this.update(options);
  }

  update(options) {
    const text = typeof options === 'string' ? { content: options } : (options ?? {});
    this.content = text.content;
    this.type = text.type || 'text/plain';
  }

  toString() {
    return this.content || '';
  }

  toJSON() {
    return { content: this.content, type: this.type };
  }

  static isDescription(value) {
    return value instanceof PostmanPropertyDescription;
  }
}

class PostmanProperty extends PropertyBase {
  constructor(options) {
    super();
    if (options === null || typeof options !== 'object') return;
    if (options.id) this.id = options.id;
    if (options.name) this.name = options.name;
    if (options.disabled !== undefined) this.disabled = Boolean(options.disabled);
    if (options.description !== undefined && options.description !== null) this.describe(options.description);
  }

  describe(content, type) {
    this.description = new PostmanPropertyDescription(type ? { content, type } : content);
  }

  toObjectResolved(scope, overrides) {
    const scopes = [scope, ...[overrides ?? []].flat()].filter(Boolean);
    return PostmanProperty.replaceSubstitutionsIn(this.toJSON(), scopes);
  }

  static replaceSubstitutions(text, ...sources) {
    return require('#substitute').replaceText(text, finder(sources));
  }

  static replaceSubstitutionsIn(value, ...sources) {
    return require('#substitute').replaceDeep(value, finder(sources));
  }

  static findSubstitutions(value) {
    const text = typeof value === 'string' ? value : JSON.stringify(value ?? null);
    return [...new Set([...text.matchAll(/\{\{([^{}]*?)\}\}/g)].map((found) => found[1]))];
  }
}

// Accepts plain objects, VariableList and VariableScope; the earlier source wins.
function finder(sources) {
  const all = sources.flat().filter(Boolean);
  return (name) => {
    for (const source of all) {
      const value = typeof source.get === 'function' ? source.get(name) : source[name];
      if (value !== undefined) return value;
    }
    return undefined;
  };
}

module.exports = { PropertyBase, PostmanProperty, PostmanPropertyDescription, plain };
