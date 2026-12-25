// Độ dài UTF-8 mà không cần TextEncoder: đối tượng đó do crate webapi cài, có thể không có.
function byteLength(text) {
  let size = 0;
  for (let at = 0; at < text.length; at += 1) {
    const unit = text.charCodeAt(at);
    if (unit < 0x80) size += 1;
    else if (unit < 0x800) size += 2;
    else if (unit >= 0xd800 && unit < 0xdc00 && at + 1 < text.length) {
      size += 4;
      at += 1;
    } else size += 3;
  }
  return size;
}

module.exports = { byteLength };
