const vendor = require('vendor/buffer');

// Bản của gói npm báo lỗi với Uint8Array thường, trong khi digest() và nhiều hàm khác trả về đúng loại đó.
vendor.Buffer.prototype.equals = function equals(other) {
  return this === other || vendor.Buffer.compare(this, other) === 0;
};

// Giới hạn độ dài chuỗi của QuickJS.
const MAX_STRING_LENGTH = 2 ** 30 - 1;

module.exports = {
  ...vendor,
  kStringMaxLength: MAX_STRING_LENGTH,
  constants: { MAX_LENGTH: vendor.kMaxLength, MAX_STRING_LENGTH },
  atob,
  btoa,
  // Phần lớn script chỉ cần Buffer, nên không nạp Blob khi chưa ai hỏi.
  get Blob() { return require('web/blob').Blob; },
  get File() { return require('web/blob').File; },
};
