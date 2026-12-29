const { lazy, constant } = require('#define');
const { PostmanRequest } = require('#sdk/request');
const { PostmanVariableScope } = require('#sdk/scope');
const { createCookies } = require('#cookies');
const { createSender, createRunner, toResponse } = require('#requests');
const { createTestFunction } = require('#tests');
const { createVisualizer } = require('#visualizer');
const { createDatasets } = require('#datasets');

class Postman {}

// The `pm` object. Each part is only built when first read, so short scripts pay nothing for unused parts.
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
  // With a failed request the test script still runs, with an empty response. Old scripts rely on that to retry.
  if (input.info.eventName === 'test') lazy(pm, 'response', () => withAssertions(toResponse(input.response)));
  lazy(pm, 'cookies', () => createCookies(input.cookies, host));
  lazy(pm, 'visualizer', () => createVisualizer(state));
  lazy(pm, 'sendRequest', () => createSender(host, () => pm));
  lazy(pm, 'execution', () => createExecution({ input, native, host, scopes, state }));
  lazy(pm, 'expect', () => chai().expect);
  constant(pm, 'require', (name) => {
    throw new Error(`pm.require does not support external packages yet: "${name}". Load the built-in libraries with require().`);
  });
  Object.defineProperty(pm, 'test', { value: createTestFunction(current, () => pm), enumerable: true });
  return pm;
}

function createExecution({ input, native, host, scopes, state }) {
  const execution = {
    setNextRequest(request) {
      // undefined only cancels an earlier call in this same script.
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
      // Rust interrupts this loop at once. The script stops here; not even catch and finally blocks run.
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

// What will be put into the request, so a script signing the body or URL gets the same signature as what is really sent.
// Long numbers and typed values differ from the source text once in JavaScript, so unchanged variables are asked from Rust.
function valueInRequest(native, name, scope, variable) {
  const kept = scope.isUntouched(variable) ? native.textOf(name, String(variable.key)) : undefined;
  return kept ?? require('#outcome').valueToSave(name, variable);
}

const SCOPE_NAMES = ['data', 'environment', 'collection', 'globals'];

// Reports a newly set value outside at once, so it is already masked if it is a secret when the script prints it. Objects
// wait until the script is done, because turning them into text runs user code.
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
      const former = input.scopes[name].formerKeys;
      if (former) Object.defineProperty(scope, 'former', { value: new Map(Object.entries(former)) });
      Object.defineProperty(scope, 'onSet', { value: (variable) => announce(native, variable) });
      Object.defineProperty(scope, 'valueInRequest', { value: (variable) => valueInRequest(native, name, scope, variable) });
      // Dataset, source and view names can be replaced too, after every variable.
      if (name === 'local') Object.defineProperty(scope, 'named', { value: (key) => native.named(key) });
      made.set(name, scope);
    }
    return made.get(name);
  };
  return { get, made };
}

// JSON cannot hold undefined, and the "json" type counts as no type.
function readVariable(variable) {
  if (variable.type === 'undefined') return { key: variable.key, value: undefined };
  return variable.type === 'json' ? { ...variable, type: 'any' } : variable;
}

module.exports = { createPm, createScopes };
