// Gọi qua globalThis vào lúc chạy, vì hàm hẹn giờ do phần chạy script cài.
const names = ['setTimeout', 'clearTimeout', 'setInterval', 'clearInterval', 'setImmediate', 'clearImmediate'];
for (const name of names) {
  const call = { [name]: (...args) => globalThis[name](...args) };
  exports[name] = call[name];
}
