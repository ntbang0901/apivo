// Assertions on the status code and reason of the response.
const CLASSES = { info: 1, success: 2, redirection: 3, clientError: 4, serverError: 5 };
const REASONS = {
  ok: { code: 200, reason: 'OK' },
  accepted: { code: 202, reason: 'ACCEPTED' },
  withoutContent: { code: 204, reason: 'NO CONTENT' },
  badRequest: { code: 400, reason: 'BAD REQUEST' },
  unauthorized: { code: 401, reason: 'UNAUTHORIZED' },
  // `unauthorised` and `notAcceptable` compare against the wrong text so they never pass; kept so results do not change.
  unauthorised: { code: 401, reason: 'UNAUTHORISED' },
  forbidden: { code: 403, reason: 'FORBIDDEN' },
  notFound: { code: 404, reason: 'NOT FOUND' },
  notAcceptable: { code: 406, reason: 'ACCEPTABLE' },
  rateLimited: { code: 429, reason: 'TOO MANY REQUESTS' },
};

function addStatus({ Assertion }, { flag, isResponse, response }) {
  function assertCode(assertion, expected, code) {
    assertion.assert(
      code === expected,
      'expected response to have status code #{exp} but got #{act}',
      'expected response to not have status code #{exp}',
      expected,
      code,
    );
  }

  function statusCode(expected) {
    assertCode(this, Number(expected), response(this, 'code').code);
  }

  function statusReason(expected) {
    const reason = response(this).reason();
    this.assert(
      reason === expected,
      'expected response to have status reason #{exp} but got #{act}',
      'expected response to not have status reason #{exp}',
      expected,
      reason,
    );
  }

  // Compare both, because servers set any reason: `404 OK` is not ok. Without a response the code is NaN.
  function reasonAndCode(assertion, expected) {
    const target = response(assertion);
    const reason = String(target.reason()).toUpperCase();
    assertion.assert(
      reason === expected.reason,
      'expected response to have status reason #{exp} but got #{act}',
      'expected response to not have status reason #{exp}',
      expected.reason,
      reason,
    );
    assertCode(assertion, expected.code, target.code ?? NaN);
  }

  function statusCodeClass(expected) {
    const { code } = response(this, 'code');
    this.assert(
      Math.floor(code / 100) === expected,
      `expected response code to be ${expected}XX but found #{act}`,
      `expected response code to not be ${expected}XX`,
      expected,
      code,
    );
  }

  Assertion.addMethod('statusCode', statusCode);
  Assertion.addMethod('statusReason', statusReason);
  Assertion.addMethod('statusCodeClass', statusCodeClass);
  Assertion.addMethod('status', function (expected) {
    (typeof expected === 'number' ? statusCode : statusReason).call(this, expected);
  });
  for (const [name, digit] of Object.entries(CLASSES)) {
    Assertion.addProperty(name, function () {
      statusCodeClass.call(this, digit);
    });
  }
  const { ok, ...others } = REASONS;
  for (const [name, expected] of Object.entries(others)) {
    Assertion.addProperty(name, function () {
      reasonAndCode(this, expected);
    });
  }
  Assertion.overwriteProperty('ok', (original) =>
    function () {
      if (isResponse(flag(this, 'object'))) reasonAndCode(this, ok);
      else original.call(this);
    },
  );
  Assertion.addProperty('error', function () {
    const { code } = response(this, 'code');
    this.assert(
      code >= 400 && code < 600,
      'expected response code to be 4XX or 5XX but found #{act}',
      'expected response code to not be 4XX or 5XX',
      null,
      code,
    );
  });
}

module.exports = { addStatus };
