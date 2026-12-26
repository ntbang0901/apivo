// Đếm liền qua mọi script của môi trường: số hiệu cũ còn trong biến toàn cục không được trùng timer của script sau.
let next = 1;

const atLeastOne = (delay) => (delay >= 1 ? delay : 1);

// setTimeout và họ hàng. Rust giữ đồng hồ và gọi `fire` khi tới giờ.
function createTimers(native, report) {
  const timers = new Map();
  let firing = false;

  function start(run, delay, args, repeat) {
    if (typeof run !== 'function') throw new TypeError(`Hàm hẹn giờ cần một hàm, nhưng nhận được ${typeof run}`);
    const id = next;
    next += 1;
    const wait = Math.min(Math.max(Number(delay) || 0, 0), 2 ** 31);
    timers.set(id, { run, args, wait, repeat });
    // Timer tự đặt lại chính nó (setInterval, hay setTimeout gọi trong setTimeout) có thể chạy mãi.
    native.startTimer(id, wait, repeat || firing);
    return id;
  }

  function stop(id) {
    if (timers.delete(Number(id))) native.stopTimer(Number(id));
  }

  function fire(id) {
    const timer = timers.get(id);
    if (!timer) return;
    if (timer.repeat) native.startTimer(id, timer.wait, true);
    else timers.delete(id);
    firing = true;
    try {
      timer.run(...timer.args);
    } catch (error) {
      report(error);
    } finally {
      firing = false;
    }
  }

  // Tối thiểu 1 ms như Node, nên setImmediate luôn chạy trước setTimeout(run, 0).
  const setTimeout = (run, delay, ...args) => start(run, atLeastOne(delay), args, false);
  // Crate webapi gọi hàm này cho `AbortSignal.timeout`: timer không giữ script chạy tiếp khi mọi việc khác đã xong.
  Object.defineProperty(setTimeout, 'unref', { value: native.unrefTimer });

  const api = {
    setTimeout,
    setInterval: (run, delay, ...args) => start(run, atLeastOne(delay), args, true),
    setImmediate: (run, ...args) => start(run, 0, args, false),
    clearTimeout: stop,
    clearInterval: stop,
    clearImmediate: stop,
  };
  return { api, fire };
}

// Các hàm hẹn giờ mà mỗi lần gọi mới biết việc thuộc về script nào.
function sharedTimers(current, own) {
  const api = {};
  for (const name of ['setTimeout', 'setInterval', 'setImmediate']) api[name] = (...args) => current()?.timers[name](...args);
  for (const name of ['clearTimeout', 'clearInterval', 'clearImmediate']) {
    api[name] = (id) => {
      own?.[name](id);
      current()?.timers[name](id);
    };
  }
  Object.defineProperty(api.setTimeout, 'unref', { value: (id) => current()?.timers.setTimeout.unref(id) });
  return api;
}

module.exports = { createTimers, sharedTimers };
