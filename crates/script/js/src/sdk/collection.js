const { PostmanProperty, plain } = require('#sdk/property');
const { PostmanPropertyList } = require('#sdk/list');
const { PostmanVariableList } = require('#sdk/variable');
const { PostmanRequest } = require('#sdk/request');
const { PostmanRequestAuth } = require('#sdk/auth');
const { PostmanResponse } = require('#sdk/response');
const { uuid } = require('#random');

const SCHEMA = 'https://schema.getpostman.com/json/collection/v2.1.0/collection.json';

class PostmanScript extends PostmanProperty {
  static propertyName = 'script';

  constructor(options) {
    const source = typeof options === 'string' || Array.isArray(options) ? { exec: options } : (options ?? {});
    super({ ...source, id: source.id ?? uuid() });
    this.type = source.type ?? 'text/javascript';
    this.exec = typeof source.exec === 'string' ? source.exec.split(/\r?\n/) : source.exec;
  }

  toSource() {
    return this.exec?.join('\n');
  }

  static isScript(value) {
    return value instanceof PostmanScript;
  }
}

class PostmanEvent extends PostmanProperty {
  static propertyName = 'event';

  constructor(options) {
    super(options);
    this.listen = options?.listen;
    this.update(options);
  }

  update(options) {
    if (options?.script !== undefined) this.script = PostmanScript.isScript(options.script) ? options.script : new PostmanScript(options.script);
  }
}

class PostmanEventList extends PostmanPropertyList {
  constructor(parent, events) {
    super(PostmanEvent, parent, events);
  }

  listenersOwn(name) {
    return this.filter((event) => event.listen === name);
  }

  // Events of the parent level run first.
  listeners(name) {
    const above = this.parent()?.parent?.()?.parent?.()?.events;
    return [...(above?.listeners(name) ?? []), ...this.listenersOwn(name)];
  }
}

class PostmanItem extends PostmanProperty {
  static propertyName = 'item';

  constructor(options) {
    super({ ...options, id: options?.id ?? options?._postman_id ?? uuid() });
    this.request = options?.request ? new PostmanRequest(options.request) : undefined;
    this.responses = new PostmanPropertyList(PostmanResponse, this, options?.response);
    this.events = new PostmanEventList(this, options?.event);
  }

  getAuth() {
    return this.request?.auth ?? this.findInParents('auth');
  }

  getEvents(name) {
    return name ? this.events.listenersOwn(name) : this.events.all();
  }

  getPath() {
    const path = [this.name];
    for (let at = this.parent(); at; at = at.parent?.()) if (PostmanItemGroup.isItemGroup(at)) path.unshift(at.name);
    return path;
  }

  authorizeRequestUsing(type, params) {
    this.request ??= new PostmanRequest();
    this.request.authorizeUsing(type, params);
  }

  static isItem(value) {
    return value instanceof PostmanItem;
  }
}

class PostmanItemGroup extends PostmanProperty {
  static propertyName = 'itemGroup';

  constructor(options) {
    super({ ...options, id: options?.id ?? options?._postman_id ?? uuid() });
    this.items = new PostmanItemList(this, options?.item);
    this.auth = options?.auth ? new PostmanRequestAuth(options.auth, this) : undefined;
    this.events = new PostmanEventList(this, options?.event);
  }

  forEachItem(visit) {
    this.items.each((item) => (PostmanItemGroup.isItemGroup(item) ? item.forEachItem(visit) : visit(item, this)));
  }

  forEachItemGroup(visit) {
    this.items.each((item) => {
      if (!PostmanItemGroup.isItemGroup(item)) return;
      item.forEachItemGroup(visit);
      visit(item, this);
    });
  }

  oneDeep(idOrName) {
    for (const item of this.items) {
      if (item.id === idOrName || item.name === idOrName) return item;
      const found = item.oneDeep?.(idOrName);
      if (found) return found;
    }
    return undefined;
  }

  authorizeRequestsUsing(type, params) {
    this.auth ??= new PostmanRequestAuth(undefined, this);
    this.auth.use(type, params);
  }

  static isItemGroup(value) {
    return value instanceof PostmanItemGroup;
  }
}

class PostmanItemList extends PostmanPropertyList {
  constructor(parent, items) {
    super(undefined, parent, items);
  }

  make(options) {
    const ready = options instanceof PostmanItem || options instanceof PostmanItemGroup;
    const Kind = options && 'item' in options ? PostmanItemGroup : PostmanItem;
    const item = ready ? options : new Kind(options);
    item.setParent(this);
    return item;
  }
}

class PostmanPropertyVersion {
  constructor(options) {
    this.set(options);
  }

  set(options) {
    const raw = typeof options === 'string' ? options : (options?.raw ?? options?.string ?? [options?.major, options?.minor, options?.patch].join('.'));
    const [, major, minor, patch, prerelease, build] = /^v?(\d+)\.(\d+)\.(\d+)(?:-([^+]+))?(?:\+(.+))?/.exec(raw) ?? [];
    this.raw = raw;
    if (major === undefined) return;
    Object.assign(this, { major: Number(major), minor: Number(minor), patch: Number(patch) });
    Object.assign(this, { prerelease: prerelease?.split('.') ?? [], build: build?.split('.') ?? [], string: raw.replace(/^v/, '') });
  }

  toString() {
    return this.string ?? this.raw;
  }
}

class PostmanCollection extends PostmanItemGroup {
  static propertyName = 'collection';

  constructor(options, scopes) {
    const info = options?.info ?? options ?? {};
    super({ ...options, id: info._postman_id ?? info.id ?? options?.id, name: info.name, description: info.description });
    this.variables = new PostmanVariableList(this, options?.variable);
    if (scopes) this.variables.populate(scopes);
    if (info.version) this.version = new PostmanPropertyVersion(info.version);
  }

  syncVariablesFrom(source, _track, prune) {
    this.variables.syncFromObject(source, prune);
  }

  syncVariablesTo(target) {
    return this.variables.syncToObject(target);
  }

  toJSON() {
    const { id, name, description, version, ...rest } = super.toJSON();
    const info = { _postman_id: id, name, schema: SCHEMA };
    if (version) info.version = plain(version);
    if (description) info.description = description;
    return { ...rest, info };
  }

  static isCollection(value) {
    return value instanceof PostmanCollection;
  }
}

module.exports = {
  PostmanCollection,
  PostmanEvent,
  PostmanEventList,
  PostmanItem,
  PostmanItemGroup,
  PostmanScript,
  PostmanPropertyVersion,
};
