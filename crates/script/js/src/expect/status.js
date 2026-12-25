// Phép kiểm tra mã và lý do của response.
const CLASSES = { info: 1, success: 2, redirection: 3, clientError: 4, serverError: 5 };
const REASONS = {
  accepted: { code: 202, reason: 'ACCEPTED' },
  badRequest: { code: 400, reason: 'BAD REQUEST' },
  unauthorized: { code: 401, reason: 'UNAUTHORIZED' },
  // Postman so với chữ này nên phép kiểm tra không bao giờ đạt; giữ vậy để kết quả không đổi.
  unauthorised: { code: 401, reason: 'UNAUTHORISED' },
  forbidden: { code: 403, reason: 'FORBIDDEN' },
  notFound: { code: 404, reason: 'NOT FOUND' },
  rateLimited: { code: 429, reason: 'TOO MANY REQUESTS' },
};

function addStatus({ Assertion }, { flag, isResponse, response }) {
  function statusCode(expected) {
    const { code } = response(this, 'code');
    this.assert(
      code === Number(expected),
      'expected response to have status code #{exp} but got #{act}',
      'expected response to not have status code #{exp}',
      Number(expected),
      code,
    );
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

  function upperReason(assertion, expected) {
    const actual = String(response(assertion, 'code').reason()).toUpperCase();
    assertion.assert(
      actual === expected,
      'expected response to have status reason #{exp} but got #{act}',
      'expected response to not have status reason #{exp}',
      expected,
      actual,
    );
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
  for (const [name, { reason }] of Object.entries(REASONS)) {
    Assertion.addProperty(name, function () {
      upperReason(this, reason);
    });
  }
  Assertion.overwriteProperty('ok', (original) =>
    function () {
      if (isResponse(flag(this, 'object'))) upperReason(this, 'OK');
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
