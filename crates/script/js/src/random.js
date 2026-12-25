// UUID v4. Lấy byte ngẫu nhiên từ hệ điều hành qua Rust, không dùng Math.random.
let source = () => {
  throw new Error('chưa có nguồn số ngẫu nhiên');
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
