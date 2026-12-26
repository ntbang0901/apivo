// Cách Postman gọi tên từng loại nội dung, lấy từ kết quả chạy thật. Script đặt tên file tải về theo các tên này.

// Loại đầu tiên khớp thắng. Ảnh SVG là ảnh, còn XHTML là XML.
const FORMATS = [
  [/^image\//, 'image', 'image'],
  [/^audio\//, 'audio', 'audio'],
  [/^video\//, 'video', 'video'],
  [/^application\/pdf$/, 'embed', 'pdf'],
  [/json/, 'text', 'json'],
  [/xml/, 'text', 'xml'],
  [/html/, 'text', 'html'],
  [/yaml/, 'text', 'yaml'],
  [/jwt/, 'text', 'jwt'],
  [/script/, 'text', 'script'],
  [/css/, 'text', 'stylesheet'],
  [/opendocument\.text/, 'text', 'text'],
  [/^text(\/|$)|x-www-form-urlencoded/, 'text', 'plain'],
];
// Các nhóm còn lại giữ tên nhóm; nhóm lạ là "unknown".
const GROUPS = new Set(['application', 'multipart', 'message']);

const EXTENSIONS = {
  'application/atom+xml': 'atom',
  'application/ecmascript': 'es',
  'application/epub+zip': 'epub',
  'application/gzip': 'gz',
  'application/java-archive': 'jar',
  'application/javascript': 'js',
  'application/json': 'json',
  'application/ld+json': 'jsonld',
  'application/msword': 'doc',
  'application/octet-stream': 'bin',
  'application/pdf': 'pdf',
  'application/postscript': 'ai',
  'application/rss+xml': 'rss',
  'application/rtf': 'rtf',
  'application/vnd.android.package-archive': 'apk',
  'application/vnd.ms-excel': 'xls',
  'application/vnd.ms-powerpoint': 'ppt',
  'application/vnd.oasis.opendocument.text': 'odt',
  'application/vnd.openxmlformats-officedocument.presentationml.presentation': 'pptx',
  'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet': 'xlsx',
  'application/vnd.openxmlformats-officedocument.wordprocessingml.document': 'docx',
  'application/wasm': 'wasm',
  'application/x-7z-compressed': '7z',
  'application/x-bzip2': 'bz2',
  'application/x-msdownload': 'exe',
  'application/x-rar-compressed': 'rar',
  'application/x-sh': 'sh',
  'application/x-shockwave-flash': 'swf',
  'application/x-tar': 'tar',
  'application/xhtml+xml': 'xhtml',
  'application/xml': 'xml',
  'application/zip': 'zip',
  'audio/mp4': 'm4a',
  'audio/mpeg': 'mpga',
  'audio/ogg': 'oga',
  'audio/wav': 'wav',
  'font/ttf': 'ttf',
  'font/woff': 'woff',
  'font/woff2': 'woff2',
  'image/bmp': 'bmp',
  'image/gif': 'gif',
  'image/heic': 'heic',
  'image/jpeg': 'jpeg',
  'image/png': 'png',
  'image/svg+xml': 'svg',
  'image/tiff': 'tif',
  'image/vnd.microsoft.icon': 'ico',
  'image/webp': 'webp',
  'image/x-icon': 'ico',
  'message/rfc822': 'eml',
  'model/gltf+json': 'gltf',
  'text/calendar': 'ics',
  'text/css': 'css',
  'text/csv': 'csv',
  'text/html': 'html',
  'text/markdown': 'markdown',
  'text/plain': 'txt',
  'text/rtf': 'rtf',
  'text/vcard': 'vcard',
  'text/xml': 'xml',
  'text/yaml': 'yaml',
  'video/mp4': 'mp4',
  'video/quicktime': 'qt',
  'video/webm': 'webm',
  'video/x-msvideo': 'avi',
};

function describe(type) {
  const group = type.split('/')[0];
  const [, mimeType, mimeFormat] = FORMATS.find(([pattern]) => pattern.test(type)) ?? [undefined, GROUPS.has(group) ? group : 'unknown', 'raw'];
  // Không biết đuôi thì không có luôn khóa `fileExtension`.
  return { mimeType, mimeFormat, ...(Object.hasOwn(EXTENSIONS, type) && { fileExtension: EXTENSIONS[type] }) };
}

// Tên trong `filename*=` không được đọc, giống Postman.
function fileName(disposition) {
  const [, quoted, bare] = /;\s*filename\s*=\s*(?:"((?:\\.|[^"\\])*)"|([^\s;"]+))/.exec(disposition) ?? [];
  return quoted?.replace(/\\(.)/g, '$1') || bare;
}

module.exports = { describe, fileName };
