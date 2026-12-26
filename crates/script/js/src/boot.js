// Tải các file trong js/src theo tên `#tên`, mỗi file một lần, rồi vào điểm bắt đầu.
// `kept` do build.rs đưa vào: bản giữ riêng của các biến toàn cục có sẵn.
module.exports = function boot(native, registryName) {
  const cache = new Map();
  // Script có thể thay cả hàm bên trong `JSON`, nên phải tách hẳn một bản.
  kept.JSON = { parse: JSON.parse, stringify: JSON.stringify };
  const load = (name) => {
    const known = cache.get(name);
    if (known) return known.exports;
    const module = { exports: {} };
    // Ghi vào cache trước khi chạy: có vài file gọi vòng sang nhau.
    cache.set(name, module);
    native.load(name)(module, module.exports, load, kept);
    return module.exports;
  };
  return load('#main')(native, registryName);
};
