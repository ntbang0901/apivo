//# Event defaults
const e = new Event('x'); return [e.type, e.bubbles, e.cancelable, e.composed, e.defaultPrevented, e.target, e.currentTarget, e.eventPhase, e.isTrusted, typeof e.timeStamp, e.composedPath()];
//# Event options and preventDefault
const e = new Event('x', { bubbles: true, cancelable: true }); e.preventDefault(); const n = new Event('y'); n.preventDefault(); return [e.bubbles, e.cancelable, e.defaultPrevented, e.returnValue, n.defaultPrevented, n.returnValue];
//# Event needs a type
return [await fail(() => new Event()), await fail(() => Event('x'))];
//# Event constants
return [Event.NONE, Event.CAPTURING_PHASE, Event.AT_TARGET, Event.BUBBLING_PHASE];
//# CustomEvent detail
return [new CustomEvent('x', { detail: { a: 1 } }).detail, new CustomEvent('x').detail, new CustomEvent('x') instanceof Event];
//# EventTarget calls listeners in order
//! Per the DOM standard, while a listener runs currentTarget is the target and eventPhase is AT_TARGET; Node cleared them.
//= [[1, 2, 7, true, true, 2], true]
const t = new EventTarget(); const o = []; t.addEventListener('a', () => o.push(1)); t.addEventListener('a', { handleEvent(e) { o.push(2, this.k, e.target === t, e.currentTarget === t, e.eventPhase); }, k: 7 }); const r = t.dispatchEvent(new Event('a')); return [o, r];
//# EventTarget ignores duplicates and honours removal
const t = new EventTarget(); let n = 0; const f = () => n++; t.addEventListener('a', f); t.addEventListener('a', f); t.addEventListener('a', f, true); t.dispatchEvent(new Event('a')); const one = n; t.removeEventListener('a', f); t.dispatchEvent(new Event('a')); return [one, n];
//# EventTarget once
const t = new EventTarget(); let n = 0; t.addEventListener('a', () => n++, { once: true }); t.dispatchEvent(new Event('a')); t.dispatchEvent(new Event('a')); return n;
//# EventTarget returns false after preventDefault
const t = new EventTarget(); t.addEventListener('a', e => e.preventDefault()); return [t.dispatchEvent(new Event('a', { cancelable: true })), t.dispatchEvent(new Event('a'))];
//# EventTarget passive listeners cannot cancel
const t = new EventTarget(); t.addEventListener('a', e => e.preventDefault(), { passive: true }); return t.dispatchEvent(new Event('a', { cancelable: true }));
//# EventTarget stopImmediatePropagation
const t = new EventTarget(); const o = []; t.addEventListener('a', e => { o.push(1); e.stopImmediatePropagation(); }); t.addEventListener('a', () => o.push(2)); t.dispatchEvent(new Event('a')); return o;
//# EventTarget listener removed during dispatch is skipped
const t = new EventTarget(); const o = []; const f = () => o.push(2); t.addEventListener('a', () => { o.push(1); t.removeEventListener('a', f); t.addEventListener('a', () => o.push(3)); }); t.addEventListener('a', f); t.dispatchEvent(new Event('a')); return o;
//# EventTarget signal removes the listener
const t = new EventTarget(); const c = new AbortController(); let n = 0; t.addEventListener('a', () => n++, { signal: c.signal }); t.dispatchEvent(new Event('a')); c.abort(); t.dispatchEvent(new Event('a')); t.addEventListener('a', () => n++, { signal: c.signal }); t.dispatchEvent(new Event('a')); return n;
//# EventTarget rejects non-events and re-dispatch
//! The DOM standard throws InvalidStateError; Node throws an Error of its own.
//= ["TypeError", "TypeError", "DOMException"]
const t = new EventTarget(); const e = new Event('a'); let inner; t.addEventListener('a', async () => { inner = fail(() => t.dispatchEvent(e)); }); t.dispatchEvent(e); return [await fail(() => t.dispatchEvent({ type: 'a' })), await fail(() => t.dispatchEvent()), (await inner).split(' ')[0]];
//# EventTarget can be subclassed
class T extends EventTarget { constructor() { super(); this.x = 1; } } const t = new T(); let g; t.addEventListener('q', e => { g = e.target.x; }); t.dispatchEvent(new Event('q')); return [g, t instanceof EventTarget];
//# EventTarget accepts a null listener
const t = new EventTarget(); t.addEventListener('a', null); return t.dispatchEvent(new Event('a'));
//# AbortController aborts once
const c = new AbortController(); const o = []; c.signal.onabort = e => o.push('on', e.type); c.signal.addEventListener('abort', () => o.push('l')); const b = c.signal.aborted; c.abort(); c.abort('again'); return [b, c.signal.aborted, o, c.signal.reason.name, c.signal.reason.code, c.signal === c.signal];
//# AbortController custom reason
const c = new AbortController(); c.abort({ why: 1 }); let t; try { c.signal.throwIfAborted(); } catch (e) { t = e; } return [c.signal.reason, t === c.signal.reason];
//# AbortSignal cannot be constructed
return [await fail(() => new AbortSignal()), new AbortController().signal.throwIfAborted()];
//# AbortSignal.abort
const a = AbortSignal.abort(); const b = AbortSignal.abort(5); return [a.aborted, a.reason.name, a.reason instanceof DOMException, b.reason];
//# AbortSignal.timeout fires TimeoutError
const s = AbortSignal.timeout(5); const b = s.aborted; await new Promise(r => s.addEventListener('abort', r)); return [b, s.aborted, s.reason.name, s.reason.code];
//# AbortSignal.timeout rejects bad delays
return [await fail(() => AbortSignal.timeout(-1)), await fail(() => AbortSignal.timeout()), await fail(() => AbortSignal.timeout(NaN))].map(x => x.split(' ')[0]);
//# AbortSignal.any follows the first source
const a = new AbortController(); const b = new AbortController(); const s = AbortSignal.any([a.signal, b.signal]); let n = 0; s.onabort = () => n++; b.abort('b'); a.abort('a'); return [s.aborted, s.reason, n];
//# AbortSignal.any with an aborted source and with none
return [AbortSignal.any([AbortSignal.abort(1), AbortSignal.abort(2)]).reason, AbortSignal.any([]).aborted, await fail(() => AbortSignal.any([{}]))];
//# AbortSignal.any nests
const a = new AbortController(); const s = AbortSignal.any([AbortSignal.any([a.signal])]); a.abort(3); return s.reason;
//# AbortSignal onabort can be replaced and cleared
const c = new AbortController(); const o = []; c.signal.onabort = () => o.push(1); c.signal.onabort = () => o.push(2); const f = c.signal.onabort; c.abort(); const d = new AbortController(); d.signal.onabort = () => o.push(3); d.signal.onabort = null; d.abort(); return [o, typeof f, d.signal.onabort];
//# DOMException
const e = new DOMException('m', 'NotFoundError'); return [e.name, e.message, e.code, String(e), e instanceof Error, DOMException.NOT_FOUND_ERR, new DOMException().name, new DOMException('a', 'Custom').code, Object.prototype.toString.call(e)];
//# queueMicrotask runs before timers
const o = []; await new Promise(r => { setTimeout(() => { o.push('t'); r(); }, 0); queueMicrotask(() => o.push('m')); o.push('s'); }); return [o, await fail(() => queueMicrotask(1))];
//# performance.now grows
const a = performance.now(); let b = a; while (b === a) b = performance.now(); return [typeof a, b > a, Object.prototype.toString.call(performance), typeof performance.timeOrigin];
