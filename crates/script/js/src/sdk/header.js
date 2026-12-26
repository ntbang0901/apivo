const { PostmanProperty } = require('#sdk/property');
const { PostmanPropertyList } = require('#sdk/list');

class PostmanHeader extends PostmanProperty {
  static propertyName = 'header';
  static indexKey = 'key';
  static ignoreCase = true;
  static multi = true;

  constructor(options, name) {
    super(typeof options === 'object' ? options : undefined);
    const source = typeof options === 'string' ? (name === undefined ? parseLine(options) : { key: name, value: options }) : options;
    if (source?.system) this.system = true;
    this.update(source);
  }

  update(options) {
    const source = typeof options === 'string' ? parseLine(options) : options;
    this.key = source?.key ?? '';
    this.value = source?.value === undefined ? '' : source.value;
    if (source?.disabled !== undefined) this.disabled = Boolean(source.disabled);
  }

  valueOf() {
    return this.value;
  }

  toString() {
    return PostmanHeader.unparseSingle(this);
  }

  static create(value, name) {
    return new PostmanHeader(value, name);
  }

  static isHeader(value) {
    return value instanceof PostmanHeader;
  }

  static parse(text) {
    // Dòng bắt đầu bằng khoảng trắng là phần nối tiếp của header phía trên.
    const lines = String(text).replace(/\r?\n[ \t]+/g, ' ').split(/\r?\n/);
    return lines.filter((line) => line.indexOf(':') > 0).map(parseLine);
  }

  static parseSingle(line) {
    return parseLine(line);
  }

  static unparse(headers, separator = '\r\n') {
    let out = '';
    const list = headers?.members ?? headers ?? [];
    for (const header of list) if (!header.disabled) out += PostmanHeader.unparseSingle(header) + separator;
    return out;
  }

  static unparseSingle(header) {
    if (!header || typeof header !== 'object') return '';
    return `${header.key}: ${header.value}`;
  }
}

function parseLine(line) {
  const text = String(line);
  const at = text.indexOf(':');
  if (at < 0) return { key: text.trim(), value: '' };
  return { key: text.slice(0, at).trim(), value: text.slice(at + 1).trim() };
}

class PostmanHeaderList extends PostmanPropertyList {
  constructor(parent, headers) {
    super(PostmanHeader, parent, headers);
  }

  contentSize() {
    return this.count() ? require('#text').byteLength(PostmanHeader.unparse(this)) : 0;
  }

  static isHeaderList(value) {
    return value instanceof PostmanHeaderList;
  }
}

module.exports = { PostmanHeader, PostmanHeaderList };
