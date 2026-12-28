// Called through globalThis at run time, because the script runner installs the timer functions.
const names = ['setTimeout', 'clearTimeout', 'setInterval', 'clearInterval', 'setImmediate', 'clearImmediate'];
for (const name of names) {
  const call = { [name]: (...args) => globalThis[name](...args) };
  exports[name] = call[name];
}
