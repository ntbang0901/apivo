// Thay các hàm theo ngôn ngữ của QuickJS. Phần tính toán chỉ được nạp khi script gọi tới.
function install({ zoneOffset, warn }) {
  let made;
  const locale = () => {
    made ??= require('#locale').createLocale({ zoneOffset, warn });
    return made;
  };
  const replace = (target, methods) => {
    for (const [key, value] of Object.entries(methods)) {
      Object.defineProperty(target, key, { value, writable: true, configurable: true });
    }
  };
  replace(Number.prototype, {
    toLocaleString(locales, options) {
      return locale().formatNumber(this.valueOf(), locales, options);
    },
  });
  replace(BigInt.prototype, {
    toLocaleString(locales, options) {
      return locale().formatNumber(this.valueOf(), locales, options);
    },
  });
  replace(Date.prototype, {
    toLocaleString(locales, options) {
      return locale().formatDate(this, locales, options);
    },
    toLocaleDateString(locales, options) {
      return locale().formatDay(this, locales, options);
    },
    toLocaleTimeString(locales, options) {
      return locale().formatTime(this, locales, options);
    },
  });
  replace(String.prototype, {
    localeCompare(other, _locales, options) {
      return require('#collate').compare(String(this), String(other), options);
    },
  });
}

module.exports = { install };
