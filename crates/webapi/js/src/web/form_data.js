const { define, need, usv, pairs } = require('web/idl');
const { Blob, File } = require('web/blob');

const entry = (name, value, args, method) => {
  need(args, 2, method);
  if (!(value instanceof Blob)) {
    if (args.length > 2) throw new TypeError('A file name can only be given when the value is a Blob');
    return [usv(name), usv(value)];
  }
  if (value instanceof File && args[2] === undefined) return [usv(name), value];
  const file = args[2] === undefined ? 'blob' : usv(args[2]);
  return [usv(name), new File([value], file, { type: value.type, lastModified: value.lastModified })];
};

class FormData {
  #list = [];

  static {
    pairs(this, form => form.#list);
  }

  constructor(form = undefined) {
    if (form !== undefined) throw new TypeError('There is no HTML form here to read');
  }

  append(name, value) {
    this.#list.push(entry(name, value, arguments, 'append'));
  }

  delete(name) {
    this.#list;
    need(arguments, 1, 'delete');
    const key = usv(name);
    for (let i = this.#list.length - 1; i >= 0; i--) if (this.#list[i][0] === key) this.#list.splice(i, 1);
  }

  get(name) {
    this.#list;
    need(arguments, 1, 'get');
    const key = usv(name);
    return this.#list.find(([k]) => k === key)?.[1] ?? null;
  }

  getAll(name) {
    this.#list;
    need(arguments, 1, 'getAll');
    const key = usv(name);
    return this.#list.filter(([k]) => k === key).map(([, v]) => v);
  }

  has(name) {
    this.#list;
    need(arguments, 1, 'has');
    const key = usv(name);
    return this.#list.some(([k]) => k === key);
  }

  set(name, value) {
    this.#list;
    const item = entry(name, value, arguments, 'set');
    const at = this.#list.findIndex(([k]) => k === item[0]);
    if (at < 0) {
      this.#list.push(item);
      return;
    }
    this.#list[at] = item;
    for (let i = this.#list.length - 1; i > at; i--) if (this.#list[i][0] === item[0]) this.#list.splice(i, 1);
  }
}
define(FormData);

module.exports = { FormData };
