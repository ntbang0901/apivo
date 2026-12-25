// Phép kiểm tra header, body, JSON và schema.
const { parseJson } = require('#json');

function addContent({ Assertion }, { flag, eql, isResponse, isRequest, needs, response, loadVendor, warn }) {
  Assertion.addMethod('header', function (name, value) {
    const target = flag(this, 'object');
    needs(this, isResponse(target) || isRequest(target), 'request or response');
    const kind = isResponse(target) ? 'response' : 'request';
    const found = target.headers.has(String(name));
    this.assert(
      found,
      `expected ${kind} to have header with key '${name}'`,
      `expected ${kind} to not have header with key '${name}'`,
    );
    if (arguments.length < 2) return;
    const actual = target.headers.get(String(name));
    this.assert(
      actual === value,
      `expected '${name}' ${kind} header to be #{exp} but got #{act}`,
      `expected '${name}' ${kind} header to not be #{act}`,
      value,
      actual,
    );
  });

  Assertion.addProperty('withBody', function () {
    const text = response(this).text();
    this.assert(Boolean(text), 'expected response to have content in body', 'expected response to not have content in body');
  });

  const readJson = (target) => {
    try {
      return { value: parseJson(target.text()) };
    } catch (error) {
      return { error };
    }
  };

  Assertion.addProperty('json', function () {
    const { error } = readJson(response(this));
    this.assert(
      !error,
      `expected response body to be a valid json but got error ${error?.message.split('\n')[0]}`,
      'expected response body not to be a valid json',
    );
  });

  Assertion.addMethod('body', function (expected) {
    const target = response(this);
    const text = target.text();
    if (arguments.length === 0) {
      this.assert(Boolean(text), 'expected response to have content in body', 'expected response to not have content in body');
    } else if (expected instanceof RegExp) {
      this.assert(
        expected.test(text),
        'expected response body text to match #{exp} but got #{act}',
        'expected response body text #{act} to not match #{exp}',
        expected,
        text,
      );
    } else if (expected !== null && typeof expected === 'object') {
      const { value } = readJson(target);
      this.assert(
        eql(value, expected),
        'expected response body json to equal #{exp} but got #{act}',
        'expected response body json to not equal #{exp} but got #{act}',
        expected,
        value,
      );
    } else {
      this.assert(
        text === expected,
        'expected response body to equal #{exp} but got #{act}',
        'expected response body to not equal #{exp}',
        expected,
        text,
      );
    }
  });

  Assertion.addMethod('jsonBody', function (path, expected) {
    const target = response(this);
    if (arguments.length === 0) {
      new Assertion(target).to.be.json;
      this.assert(!readJson(target).error, '', 'expected response body not to be a valid json');
      return;
    }
    if (typeof path !== 'string') {
      warn('jsonBody(object) luôn đạt, giống Postman. Muốn so nội dung thì dùng pm.expect(pm.response.json()).to.eql(...).');
      return;
    }
    const { value } = readJson(target);
    const lodash = loadVendor('lodash');
    const actual = lodash.get(value, path);
    this.assert(
      lodash.has(value, path),
      `expected #{act} in response to contain property '${path}'`,
      `expected #{act} in response to not contain property '${path}'`,
      undefined,
      value,
    );
    if (arguments.length < 2) return;
    this.assert(
      eql(actual, expected),
      `expected response body json at "${path}" to contain #{exp} but got #{act}`,
      `expected response body json at "${path}" to not contain #{act}`,
      expected,
      actual,
    );
  });

  Assertion.addMethod('jsonSchema', function (schema, options) {
    new Assertion(schema).to.be.an('object');
    const target = flag(this, 'object');
    const data = isResponse(target) ? target.json() : target;
    const Ajv = loadVendor('ajv');
    const ajv = new Ajv({ allErrors: true, logger: false, ...options });
    const valid = ajv.validate(schema, data);
    this.assert(
      valid && !ajv.errors,
      `expected data to satisfy schema but found following errors: \n${ajv.errorsText()}`,
      'expected data to not satisfy schema',
      true,
      valid,
    );
  });
}

module.exports = { addContent };
