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
      // Chụp lại ngay: script sửa object sau đó thì phần hiển thị không đổi theo.
      const copy = JSON.parse(JSON.stringify({ template, data, options }));
      if (isDeeperThan(MAX_DEPTH, copy)) throw new Error(`Dữ liệu của pm.visualizer lồng quá ${MAX_DEPTH} cấp`);
      state.visualizer = copy;
    },
    clear() {
      state.visualizer = undefined;
    },
  };
}

module.exports = { createVisualizer };
