const { encode } = require('#inspect');

// `current` returns the running script: a printed line belongs to it, even if the function calling `console` was left by an earlier one.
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
