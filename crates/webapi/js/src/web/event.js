const { define, need, options } = require('web/idl');

const secret = {};
let dispatch;

class Event {
  #type;
  #bubbles;
  #cancelable;
  #composed;
  #target = null;
  #current = null;
  #phase = 0;
  #busy = false;
  #stopped = false;
  #stoppedNow = false;
  #canceled = false;
  #passive = false;
  #trusted;
  #time = performance.now();

  static {
    dispatch = (event, target, listeners) => {
      if (event.#busy) throw new DOMException('Event đang được gửi', 'InvalidStateError');
      event.#busy = true;
      event.#target = event.#current = target;
      event.#phase = 2;
      try {
        // Theo chuẩn, listener đăng ký với capture chạy trước dù chỉ có một đích.
        for (const capture of [true, false]) {
          if (event.#stopped && !capture) break;
          for (const l of [...listeners]) {
            if (l.capture !== capture || l.removed) continue;
            if (l.once) l.remove();
            event.#passive = l.passive;
            try {
              if (typeof l.callback === 'function') l.callback.call(target, event);
              else l.callback.handleEvent(event);
            } catch (e) {
              // Lỗi trong một listener không được chặn listener sau, nhưng cũng không được biến mất.
              Promise.reject(e);
            }
            event.#passive = false;
            if (event.#stoppedNow) return !event.#canceled;
          }
        }
      } finally {
        event.#busy = event.#stopped = event.#stoppedNow = false;
        event.#current = null;
        event.#phase = 0;
      }
      return !event.#canceled;
    };
  }

  constructor(type, init = undefined) {
    need(arguments, 1, 'Event');
    this.#type = `${type}`;
    const { bubbles, cancelable, composed } = options(init);
    this.#bubbles = Boolean(bubbles);
    this.#cancelable = Boolean(cancelable);
    this.#composed = Boolean(composed);
    this.#trusted = arguments[2] === secret;
  }

  get type() { return this.#type; }
  get target() { return this.#target; }
  get srcElement() { return this.#target; }
  get currentTarget() { return this.#current; }
  get eventPhase() { return this.#phase; }
  get bubbles() { return this.#bubbles; }
  get cancelable() { return this.#cancelable; }
  get composed() { return this.#composed; }
  get defaultPrevented() { return this.#canceled; }
  get isTrusted() { return this.#trusted; }
  get timeStamp() { return this.#time; }

  get returnValue() { return !this.#canceled; }
  set returnValue(value) { if (!value) this.preventDefault(); }

  get cancelBubble() { return this.#stopped; }
  set cancelBubble(value) { if (value) this.#stopped = true; }

  composedPath() { return this.#current ? [this.#current] : []; }
  preventDefault() { if (this.#cancelable && !this.#passive) this.#canceled = true; }
  stopPropagation() { this.#stopped = true; }
  stopImmediatePropagation() { this.#stopped = this.#stoppedNow = true; }
}
define(Event);
for (const [name, value] of Object.entries({ NONE: 0, CAPTURING_PHASE: 1, AT_TARGET: 2, BUBBLING_PHASE: 3 })) {
  for (const target of [Event, Event.prototype]) Object.defineProperty(target, name, { value, enumerable: true });
}

class CustomEvent extends Event {
  #detail;

  constructor(type, init = undefined) {
    super(...arguments);
    this.#detail = init?.detail ?? null;
  }

  get detail() { return this.#detail; }
}
define(CustomEvent);

class EventTarget {
  #listeners = new Map();

  addEventListener(type, callback, options = undefined) {
    const all = this.#listeners;
    need(arguments, 2, 'addEventListener');
    if (callback != null && typeof callback !== 'function' && typeof callback !== 'object') {
      throw new TypeError('Listener phải là hàm hoặc object có handleEvent');
    }
    const name = `${type}`;
    const { capture, once, passive, signal } = typeof options === 'object' && options ? options : { capture: options };
    if (signal !== undefined && !(signal instanceof AbortSignal)) throw new TypeError('signal phải là AbortSignal');
    if (callback == null || signal?.aborted) return;
    let list = all.get(name);
    if (!list) all.set(name, (list = []));
    if (list.some(l => l.callback === callback && l.capture === Boolean(capture))) return;
    const entry = { callback, capture: Boolean(capture), once: Boolean(once), passive: Boolean(passive), removed: false };
    entry.remove = () => {
      entry.removed = true;
      const i = list.indexOf(entry);
      if (i >= 0) list.splice(i, 1);
    };
    list.push(entry);
    signal?.addEventListener('abort', entry.remove, { once: true });
  }

  removeEventListener(type, callback, options = undefined) {
    const all = this.#listeners;
    need(arguments, 2, 'removeEventListener');
    const capture = Boolean(typeof options === 'object' && options ? options.capture : options);
    all.get(`${type}`)?.find(l => l.callback === callback && l.capture === capture)?.remove();
  }

  dispatchEvent(event) {
    const all = this.#listeners;
    need(arguments, 1, 'dispatchEvent');
    if (!(event instanceof Event)) throw new TypeError('dispatchEvent cần một Event');
    return dispatch(event, this, all.get(event.type) ?? []);
  }
}
define(EventTarget);

let abort;

class AbortSignal extends EventTarget {
  #aborted = false;
  #reason = undefined;
  // Với signal do any() tạo: các signal gốc mà nó đi theo. Null nếu là signal gốc.
  #sources = null;
  #dependents = [];
  #handler = null;

  static {
    abort = (signal, reason) => {
      if (signal.#aborted) return;
      const all = [signal, ...signal.#dependents.filter(d => !d.#aborted)];
      // Đặt trạng thái cho tất cả trước khi gọi listener nào, để listener luôn thấy các signal khớp nhau.
      for (const s of all) {
        s.#aborted = true;
        s.#reason = reason === undefined ? new DOMException('This operation was aborted', 'AbortError') : reason;
        reason = s.#reason;
      }
      for (const s of all) s.dispatchEvent(new Event('abort', undefined, secret));
    };
  }

  constructor() {
    if (arguments[0] !== secret) throw new TypeError('Illegal constructor');
    super();
  }

  static abort(reason = undefined) {
    const signal = new AbortSignal(secret);
    abort(signal, reason);
    return signal;
  }

  static timeout(delay) {
    need(arguments, 1, 'timeout');
    const ms = Number(delay);
    if (!(ms >= 0 && ms <= Number.MAX_SAFE_INTEGER)) throw new RangeError('Thời gian chờ không hợp lệ: ' + delay);
    const signal = new AbortSignal(secret);
    const { setTimeout } = globalThis;
    const timer = setTimeout(() => abort(signal, new DOMException('The operation was aborted due to timeout', 'TimeoutError')), ms);
    // Không giữ script chạy tiếp chỉ để chờ một thời hạn mà không ai còn quan tâm. `setTimeout` của crate script trả
    // về số như trong Postman, nên `unref` nằm trên chính hàm đó.
    setTimeout.unref?.(timer);
    return signal;
  }

  static any(signals) {
    need(arguments, 1, 'any');
    const list = [...signals];
    if (!list.every(s => s instanceof AbortSignal)) throw new TypeError('any chỉ nhận các AbortSignal');
    const result = new AbortSignal(secret);
    const done = list.find(s => s.#aborted);
    if (done) {
      result.#aborted = true;
      result.#reason = done.#reason;
      return result;
    }
    result.#sources = new Set(list.flatMap(s => (s.#sources ? [...s.#sources] : [s])));
    for (const s of result.#sources) s.#dependents.push(result);
    return result;
  }

  get aborted() { return this.#aborted; }
  get reason() { return this.#reason; }

  throwIfAborted() {
    if (this.#aborted) throw this.#reason;
  }

  get onabort() { return this.#handler?.value ?? null; }
  set onabort(value) {
    this.#handler?.stop();
    this.#handler = null;
    if (typeof value !== 'function') return;
    const call = event => value.call(this, event);
    this.addEventListener('abort', call);
    this.#handler = { value, stop: () => this.removeEventListener('abort', call) };
  }
}
define(AbortSignal);

class AbortController {
  #signal = new AbortSignal(secret);

  get signal() { return this.#signal; }
  abort(reason = undefined) { abort(this.#signal, reason); }
}
define(AbortController);

module.exports = { Event, CustomEvent, EventTarget, AbortSignal, AbortController };
