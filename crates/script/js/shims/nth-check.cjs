// css-select 1.2 calls the module itself, and was written for 1.x, which also took a blank formula and "+ 5" and
// threw a SyntaxError naming the formula as written.
const { default: nthCheck } = require('../node_modules/nth-check/lib/index.js');

module.exports = (formula) => {
  const asked = formula.trim().toLowerCase();
  const tidy = asked.replace(/\s+/g, ' ').replace(/^([+-]) (\d+)$/, '$1$2');
  try {
    return nthCheck(tidy || '0');
  } catch {
    throw new SyntaxError(`n-th rule couldn't be parsed ('${asked}')`);
  }
};
