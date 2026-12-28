const { isDeeperThan, MAX_DEPTH } = require('#outcome');

function createVisualizer(state) {
  const must = (ok, what, kind, value) => {
    if (!ok) throw new Error(`Invalid ${what.toLowerCase()}. ${what} must be ${kind}, found ${typeof value}`);
  };
  const optional = (value) => value === undefined || value === null || typeof value === 'object';

  return {
    set(template, data, options) {
      must(typeof template === 'string', 'Template', 'of type string', template);
      must(optional(data), 'Data', 'an object', data);
      must(optional(options), 'Options', 'an object', options);
      // Captured at once: later edits to the object by the script do not change what is shown.
      const copy = JSON.parse(JSON.stringify({ template, data, options }));
      if (isDeeperThan(MAX_DEPTH, copy)) throw new Error(`pm.visualizer data is nested more than ${MAX_DEPTH} levels`);
      state.visualizer = copy;
    },
    clear() {
      state.visualizer = undefined;
    },
  };
}

module.exports = { createVisualizer };
