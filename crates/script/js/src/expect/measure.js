// `responseTime` và `responseSize` vừa gọi được như hàm, vừa nối tiếp được: `.responseTime.below(200)`.
function addMeasures({ Assertion }, { flag, response }) {
  const measure = (name, read, check) => {
    Assertion.addChainableMethod(name, check, function () {
      flag(this, name, flag(this, 'object'));
      flag(this, 'object', read(response(this, name === 'responseTime' ? name : undefined)));
    });
  };
  const measured = (assertion, name) => flag(assertion, name);
  measure(
    'responseTime',
    (target) => target.responseTime,
    function (expected) {
      const actual = measured(this, 'responseTime').responseTime;
      this.assert(
        arguments.length === 0 ? actual > 0 : actual === expected,
        'expected response to have a valid response time but got #{act}',
        'expected response to not have a valid response time but got #{act}',
        null,
        actual,
      );
    },
  );
  measure(
    'responseSize',
    (target) => target.size().total,
    function (expected) {
      const actual = measured(this, 'responseSize').size().total;
      this.assert(
        arguments.length === 0 ? actual > 0 : actual === expected,
        'expected response size to equal #{act} but got #{exp}',
        'expected response to not have a valid response size but got #{act}',
        expected,
        actual,
      );
    },
  );
}

module.exports = { addMeasures };
