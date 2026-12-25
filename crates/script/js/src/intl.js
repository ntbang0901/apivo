// `Intl` và các hàm theo ngôn ngữ, thứ mà QuickJS không có hoặc lặng lẽ bỏ qua cả ngôn ngữ lẫn tùy chọn. Phần
// tính toán chỉ được nạp khi script gọi tới.
const { lazyGlobal } = require('#define');

function install({ native, warn }) {
  const zones = createZones(native);
  const warned = new Set();
  // `Intl` báo lỗi ở phần chưa hỗ trợ, còn các hàm `toLocale…` vẫn trả về kết quả theo kiểu Mỹ: chúng hay chỉ dùng
  // để in ra. Nhưng phải nói ra vì kết quả đó khác Postman.
  const gap = (what) => {
    if (!warned.has(what)) warn(`${what} chưa được hỗ trợ khi đổi số và ngày ra chữ, kết quả có thể khác Postman`);
    warned.add(what);
  };
  const replace = (target, methods) => {
    for (const [key, value] of Object.entries(methods)) {
      Object.defineProperty(target, key, { value, writable: true, configurable: true });
    }
  };
  class Gap extends Error {}
  // Gặp phần chưa hỗ trợ thì làm lại theo kiểu Mỹ, kèm những tùy chọn làm được.
  const attempt = (locales, options, usual, format) => {
    try {
      return format(locales, options, (what) => {
        throw new Gap(what);
      });
    } catch (error) {
      if (!(error instanceof Gap)) throw error;
      gap(error.message);
      return format('en-US', usual, () => {});
    }
  };
  const formatNumber = (value, locales, options) => {
    const { createNumberFormat } = require('#intl/numbers');
    return attempt(locales, options, options, (names, wanted, missing) => createNumberFormat(names, wanted, missing).format(value));
  };
  const formatDate = (date, need, locales, options) => {
    const { createDateFormat } = require('#intl/dates');
    const time = date.getTime();
    const run = (names, wanted, missing) => {
      const { format } = createDateFormat(names, wanted, need, zones, missing);
      return Number.isNaN(time) ? 'Invalid Date' : format(time);
    };
    return attempt(locales, options, options, run);
  };

  replace(Number.prototype, {
    toLocaleString(locales, options) {
      return formatNumber(this.valueOf(), locales, options);
    },
  });
  replace(BigInt.prototype, {
    toLocaleString(locales, options) {
      return formatNumber(this.valueOf(), locales, options);
    },
  });
  replace(Date.prototype, {
    toLocaleString(locales, options) {
      return formatDate(this, 'all', locales, options);
    },
    toLocaleDateString(locales, options) {
      return formatDate(this, 'date', locales, options);
    },
    toLocaleTimeString(locales, options) {
      return formatDate(this, 'time', locales, options);
    },
  });
  // `toString` có sẵn thiếu tên múi giờ mà V8 để trong ngoặc ở cuối.
  const { toString, toTimeString } = Date.prototype;
  const named = (date, text) => (Number.isNaN(date.getTime()) ? text : `${text} (${zones.title(date)})`);
  replace(Date.prototype, {
    toString() {
      return named(this, toString.call(this));
    },
    toTimeString() {
      return named(this, toTimeString.call(this));
    },
  });
  // Hàm này hay được gọi trong `sort`, nên giữ lại phần đã dựng cho những lần gọi không có tùy chọn.
  const collators = new Map();
  replace(String.prototype, {
    localeCompare(other, locales, options) {
      const { createCollator } = require('#intl/collate');
      const make = () => attempt(locales, options, options, createCollator);
      const isPlain = options === undefined && (locales === undefined || typeof locales === 'string');
      if (isPlain && !collators.has(locales)) collators.set(locales, make());
      return (isPlain ? collators.get(locales) : make()).compare(this, other);
    },
  });
  lazyGlobal(globalThis, 'Intl', () => require('#intl/api').createIntl(zones));
}

function createZones(native) {
  let local;
  const offset = (date) => -date.getTimezoneOffset();
  return {
    offset: native.zoneOffset,
    names(zone, time) {
      const [abbreviation, title] = native.zoneNames(zone, time);
      return { abbreviation, title };
    },
    local() {
      if (local !== undefined) return local;
      local = native.localZone();
      // Máy đặt múi giờ kiểu `UTC-7` thì không có tên, đành dùng độ lệch hiện tại.
      if (native.zoneOffset(local, 0) === undefined) local = shifted(offset(new Date()));
      return local;
    },
    title(date) {
      return native.zoneNames(this.local(), date.getTime())?.[1] ?? `GMT${shifted(offset(date))}`;
    },
  };
}

function shifted(minutes) {
  const pad = (value) => String(value).padStart(2, '0');
  const size = Math.abs(minutes);
  return `${minutes < 0 ? '-' : '+'}${pad(Math.floor(size / 60))}:${pad(size % 60)}`;
}

module.exports = { install };
