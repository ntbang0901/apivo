const { lazy, constant } = require('#define');
const { PostmanRequest } = require('#sdk/request');
const { PostmanVariableScope } = require('#sdk/scope');
const { createCookies } = require('#cookies');
const { createSender, createRunner, toResponse } = require('#requests');
const { createTestFunction } = require('#tests');
const { createVisualizer } = require('#visualizer');
const { createDatasets } = require('#datasets');

class Postman {}

// Đối tượng `pm`. Mỗi phần chỉ được dựng khi script đọc tới lần đầu, nên script ngắn không trả giá cho phần không dùng.
function createPm({ input, native, host, current, scopes, state }) {
  const pm = new Postman();
  const { info } = input;
  const chai = () => require('#expect').chai();
  const withAssertions = (target) => {
    Object.defineProperty(target, 'to', { get: () => chai().expect(target).to, configurable: true });
    return target;
  };

  lazy(pm, 'info', () => {
    const out = {};
    for (const [key, value] of Object.entries(info)) constant(out, key, value);
    return out;
  });
  lazy(pm, 'vault', () => ({
    get: (key) => host.call('vault', { command: 'get', key: String(key) }).then((value) => value ?? undefined),
    set: (key, value) => host.call('vault', { command: 'set', key: String(key), value: String(value) }).then(() => undefined),
    unset: (key) => host.call('vault', { command: 'unset', key: String(key) }).then(() => undefined),
  }));
  lazy(pm, 'datasets', () =>
    createDatasets(host, { read: () => require('#outcome').changedScopes(scopes) }),
  );
  lazy(pm, 'globals', () => scopes.get('globals'));
  lazy(pm, 'environment', () => scopes.get('environment'));
  lazy(pm, 'collectionVariables', () => scopes.get('collection'));
  lazy(pm, 'iterationData', () => scopes.get('data'));
  lazy(pm, 'variables', () => scopes.get('local'));
  lazy(pm, 'request', () => {
    state.request = withAssertions(new PostmanRequest(input.request));
    state.requestBefore = require('#outcome').requestParts(state.request);
    return state.request;
  });
  // Request hỏng thì script test vẫn chạy, với một response rỗng. Script cũ dựa vào đó để thử lại.
  if (input.info.eventName === 'test') lazy(pm, 'response', () => withAssertions(toResponse(input.response)));
  lazy(pm, 'cookies', () => createCookies(input.cookies, host));
  lazy(pm, 'visualizer', () => createVisualizer(state));
  lazy(pm, 'sendRequest', () => createSender(host, () => pm));
  lazy(pm, 'execution', () => createExecution({ input, native, host, scopes, state }));
  lazy(pm, 'expect', () => chai().expect);
  constant(pm, 'require', (name) => {
    throw new Error(`pm.require chưa hỗ trợ gói ngoài: "${name}". Các thư viện có sẵn thì gọi bằng require().`);
  });
  Object.defineProperty(pm, 'test', { value: createTestFunction(current, () => pm), enumerable: true });
  return pm;
}

function createExecution({ input, native, host, scopes, state }) {
  const execution = {
    setNextRequest(request) {
      // undefined chỉ bỏ lời gọi trước đó trong chính script này, giống Postman.
      state.next = request === undefined ? undefined : { to: request === null ? null : String(request) };
    },
    runRequest: createRunner(host, {
      read: () => require('#outcome').changedScopes(scopes),
      apply: (changes) => applyChanges(scopes, changes),
    }),
  };
  if (input.info.eventName === 'prerequest') {
    execution.skipRequest = () => {
      if (state.isOver) return;
      native.skipRequest();
      // Rust ngắt vòng lặp này ngay. Script dừng hẳn ở đây, kể cả khối catch và finally cũng không chạy.
      for (;;);
    };
  }
  lazy(execution, 'location', () => {
    const path = [...input.location];
    constant(path, 'current', input.owner);
    return path;
  });
  return execution;
}

function applyChanges(scopes, changes) {
  for (const [name, changed] of Object.entries(changes)) {
    for (const [key, variables] of changed) scopes.get(name).adopt(key, variables);
  }
}

// Thứ sẽ được ghép vào request, để script ký body hay URL ra cùng chữ ký với thứ thật sự gửi đi. Số dài và giá trị có
// kiểu thì sang JavaScript đã khác chữ gốc, nên biến chưa đổi phải hỏi phía Rust.
function valueInRequest(native, name, scope, variable) {
  const kept = scope.isUntouched(variable) ? native.textOf(name, String(variable.key)) : undefined;
  return kept ?? require('#outcome').valueToSave(name, variable);
}

const SCOPE_NAMES = ['data', 'environment', 'collection', 'globals'];

// Báo ngay giá trị vừa đặt cho bên ngoài, để script in nó ra thì đã kịp che nếu là bí mật. Object
// phải đợi script xong, vì đổi nó ra chữ là chạy code của người dùng.
function announce(native, { key, value, type }) {
  if (value !== '' && ['string', 'number'].includes(typeof value)) {
    native.variableSet(JSON.stringify([key, String(value), String(type)]));
  }
}

function createScopes(input, native) {
  const made = new Map();
  const get = (name) => {
    if (!made.has(name)) {
      const layers = name === 'local' ? SCOPE_NAMES.map(get) : [];
      const scope = new PostmanVariableScope({ ...input.scopes[name], values: input.scopes[name].values.map(readVariable) }, layers);
      Object.defineProperty(scope, 'onSet', { value: (variable) => announce(native, variable) });
      Object.defineProperty(scope, 'valueInRequest', { value: (variable) => valueInRequest(native, name, scope, variable) });
      // Tên dataset, nguồn hay view cũng thay được, sau mọi biến.
      if (name === 'local') Object.defineProperty(scope, 'named', { value: (key) => native.named(key) });
      made.set(name, scope);
    }
    return made.get(name);
  };
  return { get, made };
}

// JSON không chứa được undefined, còn kiểu "json" thì Postman coi như không có kiểu.
function readVariable(variable) {
  if (variable.type === 'undefined') return { key: variable.key, value: undefined };
  return variable.type === 'json' ? { ...variable, type: 'any' } : variable;
}

module.exports = { createPm, createScopes };
