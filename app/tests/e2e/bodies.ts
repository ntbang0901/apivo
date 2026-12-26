export interface Body {
  type: string;
  content: string | Buffer;
  headers?: Record<string, string>;
}

/** Các kiểu nội dung để thử khung xem response. `origin` là địa chỉ mà app đã gọi tới. */
export function bodyAt(path: string, params: URLSearchParams, origin: string): Body | null {
  switch (path) {
    case '/links':
      return json({ next: `${origin}/echo?page=2`, other: 'http://localhost:1/x?a=1&b=2' });
    case '/orders.csv':
      return {
        type: 'text/csv; charset=utf-8',
        content: orders(Number(params.get('rows') ?? 500)),
      };
    case '/large':
      return { type: 'application/json', content: large(Number(params.get('mb') ?? 30)) };
    case '/log.ndjson':
      return { type: 'application/x-ndjson', content: '{"id":1,"ok":true}\n{"id":2,"ok":false}\n' };
    case '/empty.csv':
      return { type: 'text/csv', content: 'mã,khách\r\n' };
    case '/one-line':
      return json({ text: 'chữ dài '.repeat(Number(params.get('mb') ?? 5) * 110_000) });
    case '/legacy':
      return { type: 'text/plain; charset=windows-1258', content: LEGACY };
    case '/events':
      return { type: 'text/event-stream', content: EVENTS };
    case '/feed.xml':
      return { type: 'application/xml', content: FEED };
    case '/site':
      return { type: 'text/html; charset=utf-8', content: SITE };
    case '/logo.svg':
      return { type: 'image/svg+xml', content: LOGO };
    case '/style.css':
      return { type: 'text/css', content: 'body{margin:0;color:#333}a:hover{color:red}' };
    case '/broken':
      return { type: 'application/json', content: '{"tên": "Số đỏ", "giá": }' };
    case '/bytes':
      return { type: 'application/octet-stream', content: noise(Number(params.get('mb') ?? 1)) };
    case '/msgpack':
      return {
        type: 'application/msgpack',
        content: Buffer.from([0x82, 0xa2, 0x69, 0x64, 0x2a, 0xa2, 0x6f, 0x6b, 0xc3]),
      };
    case '/report':
      return {
        ...json({ total: 3 }),
        headers: { 'content-disposition': "attachment; filename*=UTF-8''b%C3%A1o%20c%C3%A1o.json" },
      };
    default:
      return null;
  }
}

const json = (value: unknown): Body => ({
  type: 'application/json; charset=utf-8',
  content: JSON.stringify(value),
});

function orders(rows: number): string {
  const lines = Array.from({ length: rows }, (_, index) => {
    const customer = ['Nguyễn Thị Ánh', 'Trần "Tí" Văn', 'Lê, Hoàng', '🦗'][index % 4] ?? '';
    const quoted = /[",]/.test(customer) ? `"${customer.replaceAll('"', '""')}"` : customer;
    return `DH${index + 1},${quoted},${((index * 7919) % 900) * 1000},${index % 3 ? 'đã giao' : ''}`;
  });
  return `mã,khách,tiền,trạng thái\r\n${lines.join('\r\n')}\r\n`;
}

const made = new Map<number, string>();

/** JSON nặng chừng này MB, một dòng duy nhất như server hay gửi. */
function large(mb: number): string {
  const known = made.get(mb);
  if (known) return known;
  const row = (id: number) =>
    JSON.stringify({
      id,
      title: `Đơn hàng số ${id}`,
      price: id * 1.5,
      tags: ['văn học', 'thiếu nhi'],
      author: { name: 'Tô Hoài', born: 1920, url: `https://a.test/authors/${id}` },
    });
  const each = Buffer.byteLength(row(100_000)) + 1;
  const count = Math.ceil((mb * 1024 * 1024) / each);
  const text = `{"items":[${Array.from({ length: count }, (_, id) => row(id)).join(',')}],"cuối":"hết"}`;
  made.set(mb, text);
  return text;
}

function noise(mb: number): Buffer {
  const bytes = Buffer.alloc(mb * 1024 * 1024);
  for (let at = 0; at < bytes.length; at++) bytes[at] = (at * 31 + (at >> 8)) & 255;
  return bytes;
}

/** "Tiếng Việt: Số đỏ" trong bộ mã Windows-1258, dấu thanh là một byte riêng. */
const LEGACY = Buffer.from([
  0x54, 0x69, 0xea, 0xec, 0x6e, 0x67, 0x20, 0x56, 0x69, 0xea, 0xf2, 0x74, 0x3a, 0x20, 0x53, 0xf4,
  0xec, 0x20, 0xf0, 0x6f, 0xd2,
]);

const EVENTS = [
  ': giữ kết nối\n\n',
  'id: 1\ndata: {"text":"Xin","done":false}\n\n',
  'id: 2\ndata: {"text":" chào","done":false}\n\n',
  'event: price\nid: 3\nretry: 3000\ndata: {"book":"Số đỏ","price":{"old":45000,"new":39000}}\n\n',
  'event: note\ndata: dòng một\ndata: dòng hai\n\n',
  'event: done\ndata: [DONE]\n\n',
].join('');

const FEED = `<?xml version="1.0" encoding="UTF-8"?><feed xmlns="http://www.w3.org/2005/Atom"><title>Sách mới</title><entry id="1"><title>Số đỏ</title><price>45000</price></entry><entry id="2"><title>Tắt đèn</title><price>52000</price><!-- hết hàng --></entry></feed>`;

const SITE = `<!doctype html><html><head><title>Cửa hàng</title><style>body{font-family:sans-serif;padding:24px}</style></head><body><h1>Cửa hàng sách</h1><ul><li class="book">Số đỏ</li><li class="book">Tắt đèn</li></ul><script>top.hacked=1</script></body></html>`;

const LOGO = `<svg xmlns="http://www.w3.org/2000/svg" width="120" height="80"><circle cx="60" cy="40" r="32" fill="#3b5bdb"/><script>top.hacked=1</script></svg>`;
