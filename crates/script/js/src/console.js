const { encode } = require('#inspect');

// `current` trả về script đang chạy: dòng in thuộc về nó, dù hàm gọi `console` do script trước để lại.
function createConsole(current) {
  const print =
    (level) =>
    (...values) =>
      current()?.native.console(level, JSON.stringify(values.map((value) => encode(value))));
  const console = { clear: () => current()?.native.clearConsole() };
  for (const level of ['log', 'info', 'warn', 'error', 'debug']) console[level] = print(level);
  return console;
}

module.exports = { createConsole };
