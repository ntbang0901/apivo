const { define } = require('web/idl');

const { fields, ...streams } = require('vendor/web_streams');

// Thư viện giữ trạng thái trong các trường thường như _state. Để yên thì JSON.stringify(stream) báo lỗi vòng lặp, và
// console.log in ra toàn chuyện nội bộ. Setter này biến mỗi trường thành không liệt kê được ngay lần gán đầu tiên.
const hidden = Object.fromEntries(fields.map(field => [field, {
  configurable: true,
  set(value) {
    Object.defineProperty(this, field, { value, writable: true, configurable: true });
  },
}]));

for (const C of Object.values(streams)) {
  Object.defineProperties(C.prototype, hidden);
  define(C);
}
module.exports = streams;
