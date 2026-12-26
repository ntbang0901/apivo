// Chạy trong khung cách ly của trang hiển thị: dựng mẫu Handlebars như Postman, thêm vài hàm hay thiếu.
(() => {
  const view = JSON.parse(document.getElementById('s1post-view').textContent);
  const words = view.words;
  const locale = view.language === 'en' ? 'en-US' : 'vi-VN';
  const copy = () => JSON.parse(JSON.stringify(view.data ?? null));
  window.pm = { getData: (callback) => setTimeout(() => callback(null, copy()), 0) };

  const said = new Set();
  const report = (title, detail) => {
    const text = `${title}\n${detail}`;
    if (said.has(text) || said.size > 20) return;
    said.add(text);
    const box = document.createElement('pre');
    box.className = 's1post-error';
    box.setAttribute('role', 'alert');
    box.textContent = text;
    (document.body || document.documentElement).prepend(box);
  };
  addEventListener('error', (event) => event.message && report(words.error, event.message));
  addEventListener('unhandledrejection', (event) => report(words.error, String(event.reason)));
  document.addEventListener('securitypolicyviolation', (event) =>
    report(words.blocked, `${event.blockedURI || event.violatedDirective}: ${words.blockedWhy}`),
  );

  // Trong app thì link mở bằng trình duyệt ngoài; file đã lưu thì link chạy như thường. Lời xin mở đi
  // qua một kênh riêng, lập trước khi script của mẫu chạy, và chỉ được gửi từ một cú bấm thật: script
  // của mẫu không tự mở được trang nào.
  if (parent !== window) {
    const addressOf = (text) => {
      try {
        return new URL(text, document.baseURI);
      } catch {
        return null;
      }
    };
    const { port1, port2 } = new MessageChannel();
    const ask = port1.postMessage.bind(port1);
    parent.postMessage({ s1post: 'visualizer' }, '*', [port2]);
    document.addEventListener(
      'click',
      (event) => {
        const link = event.target.closest?.('a[href], area[href]');
        if (!link || link.getAttribute('href').startsWith('#')) return;
        // Link trong SVG để địa chỉ ở chỗ khác và không có `protocol`.
        const address = addressOf(link.href.baseVal ?? link.href);
        if (!['http:', 'https:', 'mailto:'].includes(address?.protocol)) return;
        event.preventDefault();
        if (event.isTrusted) ask({ open: address.href });
      },
      true,
    );
  }

  const number = (value, options) => new Intl.NumberFormat(locale, options).format(Number(value));
  const join = (list, separator) => (Array.isArray(list) ? list.join(typeof separator === 'string' ? separator : ', ') : '');
  const helpers = {
    eq: (a, b) => a === b,
    ne: (a, b) => a !== b,
    gt: (a, b) => a > b,
    gte: (a, b) => a >= b,
    lt: (a, b) => a < b,
    lte: (a, b) => a <= b,
    and: (...values) => values.every(Boolean),
    or: (...values) => values.some(Boolean),
    not: (value) => !value,
    add: (a, b) => Number(a) + Number(b),
    sub: (a, b) => Number(a) - Number(b),
    mul: (a, b) => Number(a) * Number(b),
    div: (a, b) => Number(a) / Number(b),
    mod: (a, b) => Number(a) % Number(b),
    round: (value, digits) => Number(Number(value).toFixed(typeof digits === 'number' ? digits : 0)),
    number: (value, digits) =>
      number(value, typeof digits === 'number' ? { minimumFractionDigits: digits, maximumFractionDigits: digits } : {}),
    currency: (value, code) => number(value, { style: 'currency', currency: typeof code === 'string' ? code : 'VND' }),
    date: (value, style) => {
      const date = new Date(value);
      if (Number.isNaN(date.getTime())) return String(value);
      const length = typeof style === 'string' ? style : 'medium';
      return new Intl.DateTimeFormat(locale, { dateStyle: length, timeStyle: 'short' }).format(date);
    },
    json: (value) => JSON.stringify(value, null, 2),
    join,
    length: (value) => (value && typeof value === 'object' && !Array.isArray(value) ? Object.keys(value).length : (value?.length ?? 0)),
  };

  // Dữ liệu có trường trùng tên một hàm, ví dụ `{{date}}`, thì viết không tham số vẫn là đọc trường đó.
  const register = (name, run) =>
    Handlebars.registerHelper(name, function (...args) {
      const options = args.pop();
      if (args.length) {
        const result = run.apply(this, args);
        // `{{#eq a b}}…{{else}}…{{/eq}}` cũng phải chạy, không chỉ `{{#if (eq a b)}}`.
        if (!options.fn || typeof result !== 'boolean') return result;
        return result ? options.fn(this) : options.inverse(this);
      }
      const own = this?.[name];
      const value = typeof own === 'function' ? own.call(this) : own;
      return options.fn ? Handlebars.helpers.blockHelperMissing.call(this, value, options) : value;
    });

  window.s1postRender = () => {
    const template = view.template;
    try {
      for (const [name, run] of Object.entries(helpers)) register(name, run);
      const { helpers: own, ...options } = view.options ?? {};
      for (const [name, source] of Object.entries(own ?? {})) {
        Handlebars.registerHelper(name, typeof source === 'string' ? new Function(`return (${source})`)() : source);
      }
      document.write(Handlebars.compile(template, options)(copy() ?? {}));
    } catch (error) {
      const line = error.lineNumber ?? Number(/on line (\d+)/.exec(error.message)?.[1]);
      const at = line ? `\n${words.line} ${line}: ${template.split('\n')[line - 1] ?? ''}` : '';
      report(words.broken, `${error.message}${at}`);
    }
  };
})();
