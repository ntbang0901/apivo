// `pm.datasets(id)`. The result of a query stays on the Rust side and the script takes it in pieces, so a large table
// does not have to be in memory all at once.

const MOST_ROWS = 100000;
const PARAMS = ['string', 'number', 'boolean'];

function createDatasets(host, variables) {
  return (id) => {
    if (typeof id !== 'string' || !id) throw new TypeError('pm.datasets() needs a dataset ID or name');
    const open = async (what, params = []) => {
      if (!Array.isArray(params)) throw new TypeError('query parameters must be an array');
      if (!params.every((value) => value === null || PARAMS.includes(typeof value))) {
        throw new TypeError('parameters may only be strings, numbers, true, false or null');
      }
      return result(host, await host.call('dataset', { command: 'open', dataset: id, params, ...what }));
    };
    return {
      executeView: async (view, params) => open({ view: String(view), scopes: variables.read() }, params),
      executeQuery: async (sql, params, options) => open({ sql: String(sql), source: options?.source }, params),
    };
  };
}

function result(host, first) {
  const { cursor, columns } = first;
  // When it fits in one piece keep it, so it can be read any number of times.
  const whole = first.done;
  let batch = first.rows;
  let done = first.done;
  let taken = false;

  async function* read() {
    if (whole) {
      yield* first.rows;
      return;
    }
    if (taken) throw new Error('these rows have already been read; run the query again to read from the start');
    taken = true;
    try {
      for (;;) {
        yield* batch;
        if (done) return;
        ({ rows: batch, done } = await host.call('dataset', { command: 'next', cursor }));
      }
    } finally {
      // Leaving the loop early discards the result.
      if (!done) host.call('dataset', { command: 'close', cursor });
    }
  }

  const rows = { [Symbol.asyncIterator]: read };
  const toArray = async () => {
    const all = [];
    for await (const row of rows) {
      if (all.length === MOST_ROWS) {
        throw new Error(`toArray() returns at most ${MOST_ROWS} rows; add a LIMIT or iterate with for await`);
      }
      all.push(row);
    }
    return all;
  };
  return { columns, rows, toArray };
}

module.exports = { createDatasets };
