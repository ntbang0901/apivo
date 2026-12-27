// `pm.datasets(id)`. Kết quả của câu nằm ở phía Rust, script lấy từng phần nên bảng lớn không phải vào bộ
// nhớ cùng một lúc.

const MOST_ROWS = 100000;
const PARAMS = ['string', 'number', 'boolean'];

function createDatasets(host, variables) {
  return (id) => {
    if (typeof id !== 'string' || !id) throw new TypeError('pm.datasets() cần ID hoặc tên của dataset');
    const open = async (what, params = []) => {
      if (!Array.isArray(params)) throw new TypeError('tham số của câu phải là một mảng');
      if (!params.every((value) => value === null || PARAMS.includes(typeof value))) {
        throw new TypeError('tham số chỉ nhận chữ, số, true, false hoặc null');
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
  // Vừa trong một phần thì giữ luôn, đọc mấy lần cũng được.
  const whole = first.done;
  let batch = first.rows;
  let done = first.done;
  let taken = false;

  async function* read() {
    if (whole) {
      yield* first.rows;
      return;
    }
    if (taken) throw new Error('các dòng này đã được đọc, hãy chạy lại câu để đọc từ đầu');
    taken = true;
    try {
      for (;;) {
        yield* batch;
        if (done) return;
        ({ rows: batch, done } = await host.call('dataset', { command: 'next', cursor }));
      }
    } finally {
      // Thoát vòng lặp sớm thì bỏ kết quả đi.
      if (!done) host.call('dataset', { command: 'close', cursor });
    }
  }

  const rows = { [Symbol.asyncIterator]: read };
  const toArray = async () => {
    const all = [];
    for await (const row of rows) {
      if (all.length === MOST_ROWS) {
        throw new Error(`toArray() lấy được nhiều nhất ${MOST_ROWS} dòng, hãy thêm LIMIT hoặc duyệt bằng for await`);
      }
      all.push(row);
    }
    return all;
  };
  return { columns, rows, toArray };
}

module.exports = { createDatasets };
