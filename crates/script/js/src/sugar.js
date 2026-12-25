// Hàm mà SugarJS gắn thêm vào mảng, chuỗi, số, ngày. Postman gắn sẵn cho mọi script, nhưng rất ít script dùng, nên ở đây
// chỉ có tên hàm; thư viện được nạp ở lần đầu script chạm tới một tên.
const { defineProperty, deleteProperty, getOwnPropertyDescriptor, ownKeys } = Reflect;

let installed = false;

function install(modules) {
  if (installed) return;
  installed = true;
  const placed = [];

  function load() {
    for (const [target, name, get] of placed.splice(0)) {
      if (getOwnPropertyDescriptor(target, name)?.get === get) deleteProperty(target, name);
    }
    // Sugar ghi đè cả hàm có sẵn như map và trim, cùng hàm mà script tự viết. Giữ nguyên những hàm đó.
    const kept = targets.map((target) => [target, ownKeys(target).map((key) => [key, getOwnPropertyDescriptor(target, key)])]);
    modules.loadVendor('sugar');
    for (const [target, properties] of kept) {
      for (const [key, descriptor] of properties) defineProperty(target, key, descriptor);
    }
  }

  const targets = [];
  for (const [className, lists] of Object.entries(modules.loadVendor('sugar-names'))) {
    const owner = globalThis[className];
    [owner, owner.prototype].forEach((target, at) => {
      targets.push(target);
      for (const name of lists[at]) {
        if (Object.hasOwn(target, name)) continue;
        const get = function () {
          load();
          return this[name];
        };
        const set = function (value) {
          if (this === undefined || this === null || (typeof this !== 'object' && typeof this !== 'function')) return;
          const own = { value, writable: true, configurable: true, enumerable: this !== target };
          if (!defineProperty(this, name, own)) throw new TypeError(`không gán được "${name}" vào object đã khóa`);
        };
        defineProperty(target, name, { get, set, configurable: true });
        placed.push([target, name, get]);
      }
    });
  }
}

module.exports = { install };
