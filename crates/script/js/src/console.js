const { encode } = require('#inspect');

function createConsole(native) {
  const print =
    (level) =>
    (...values) =>
      native.console(level, JSON.stringify(values.map((value) => encode(value))));
  const console = { clear: () => native.clearConsole() };
  for (const level of ['log', 'info', 'warn', 'error', 'debug']) console[level] = print(level);
  return console;
}

module.exports = { createConsole };
