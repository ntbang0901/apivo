// UUID v4. Random bytes come from the operating system through Rust, not Math.random.
let source = () => {
  throw new Error('there is no source of random numbers yet');
};

function uuid() {
  return source();
}

module.exports = {
  uuid,
  setSource(make) {
    source = make;
  },
};
