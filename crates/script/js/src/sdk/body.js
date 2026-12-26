const { PropertyBase, PostmanProperty, plain } = require('#sdk/property');
const { PostmanPropertyList } = require('#sdk/list');
const { PostmanQueryParam } = require('#sdk/url');

class PostmanFormParam extends PostmanProperty {
  static propertyName = 'formParam';
  static indexKey = 'key';
  static multi = true;

  constructor(options) {
    super(options);
    this.update(options);
  }

  update(options) {
    const source = options ?? {};
    this.key = source.key ?? '';
    this.value = source.value ?? (source.type === 'file' ? undefined : '');
    for (const field of ['type', 'src', 'fileName', 'contentType']) {
      if (source[field] !== undefined) this[field] = source[field];
    }
    if (source.disabled !== undefined) this.disabled = Boolean(source.disabled);
  }

  valueOf() {
    return this.value;
  }

  toString() {
    return `${this.key}=${this.value}`;
  }

  static parse(text) {
    return PostmanQueryParam.parse(text);
  }
}

const MODES = { raw: 'raw', formdata: 'formdata', urlencoded: 'urlencoded', file: 'file', graphql: 'graphql' };

class PostmanRequestBody extends PropertyBase {
  static propertyName = 'body';
  static MODES = MODES;

  constructor(options) {
    super();
    if (options) this.update(options);
  }

  update(options) {
    const source = typeof options === 'string' ? { mode: MODES.raw, raw: options } : options;
    // Không có `mode` thì Postman coi như không có body, dù có `raw`.
    if (!source.mode) return;
    const { urlencoded, formdata, file } = source;
    // Mẫu mã phổ biến ghi mode là 'application/json' hay 'text'; Postman gửi các body đó như `raw`.
    this.mode = MODES[String(source.mode).toLowerCase()] ?? MODES.raw;
    this.raw = source.raw ?? (this.mode === MODES.raw ? '' : undefined);
    const list = (Type, mode, items) => (items || this.mode === mode ? new PostmanPropertyList(Type, this, items) : undefined);
    this.urlencoded = list(PostmanQueryParam, MODES.urlencoded, urlencoded);
    this.formdata = list(PostmanFormParam, MODES.formdata, formdata);
    this.file = typeof file === 'string' ? { src: file } : file;
    this.graphql = source.graphql ?? (this.mode === MODES.graphql ? {} : undefined);
    this.options = source.options;
    this.disabled = source.disabled ? true : undefined;
  }

  toString() {
    if (this.mode === MODES.raw) return text(this.raw);
    if (this.mode === MODES.urlencoded) return PostmanQueryParam.unparse(this.urlencoded);
    return '';
  }

  isEmpty() {
    const content = this[this.mode];
    if (!this.mode || content === undefined || content === null) return true;
    if (this.mode === MODES.raw) return text(content) === '';
    if (this.mode === MODES.file) return !(content.src || content.content);
    return typeof content.count === 'function' ? content.count() === 0 : Object.keys(content).length === 0;
  }

  toJSON() {
    const out = {};
    for (const key of ['mode', 'raw', 'urlencoded', 'formdata', 'file', 'graphql', 'options', 'disabled']) {
      if (this[key] !== undefined) out[key] = plain(this[key]);
    }
    return out;
  }
}

function text(value) {
  return value === undefined || value === null ? '' : String(value);
}

module.exports = { PostmanFormParam, PostmanRequestBody };
