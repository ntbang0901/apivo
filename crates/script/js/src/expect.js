// pm.expect: chai cộng thêm các phép kiểm tra trên request và response, câu lỗi giống Postman.
const { PostmanRequest } = require('#sdk/request');
const { PostmanResponse } = require('#sdk/response');
const { addStatus } = require('#expect/status');
const { addContent } = require('#expect/content');
const { addMeasures } = require('#expect/measure');

let loadVendor;
let warn;
let ready;

function chai() {
  if (!ready) {
    ready = loadVendor('chai');
    ready.use(plugin);
  }
  return ready;
}

function plugin(library, { flag, eql }) {
  const { Assertion } = library;
  const { isResponse } = PostmanResponse;
  const { isRequest } = PostmanRequest;

  const needs = (assertion, ok, what) => new Assertion(flag(assertion, 'object')).assert(ok, `expecting a postman ${what} object but got #{this}`);
  const response = (assertion, property) => {
    const target = flag(assertion, 'object');
    needs(assertion, isResponse(target), 'response');
    if (property && target[property] === undefined) new Assertion(target).to.have.property(property);
    return target;
  };

  const kinds = {
    postmanRequest: [isRequest, 'request'],
    postmanResponse: [isResponse, 'response'],
    postmanRequestOrResponse: [(target) => isResponse(target) || isRequest(target), 'request or response'],
  };
  for (const [name, [check, what]] of Object.entries(kinds)) {
    Assertion.addProperty(name, function () {
      needs(this, check(flag(this, 'object')), what);
    });
  }

  const tools = { flag, eql, isResponse, isRequest, needs, response, loadVendor, warn };
  addStatus(library, tools);
  addContent(library, tools);
  addMeasures(library, tools);
}

module.exports = {
  chai,
  setup(options) {
    ({ loadVendor, warn } = options);
  },
};
