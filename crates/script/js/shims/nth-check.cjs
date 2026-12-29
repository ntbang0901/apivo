// css-select 1.2 calls the module itself, and was written for 1.x, which also took a blank formula and "+ 5".
const { default: nthCheck } = require('../node_modules/nth-check/lib/index.js');

module.exports = (formula) => {
  const tidy = formula.replace(/\s+/g, ' ').trim();
  return nthCheck(tidy.replace(/^([+-]) (\d+)$/, '$1$2') || '0');
};
