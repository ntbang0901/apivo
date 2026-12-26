import beautify from 'js-beautify';
import type { BeautifyJob } from './beautify';

self.onmessage = ({ data: { kind, text, indent } }: MessageEvent<BeautifyJob>) => {
  const options = {
    indent_size: indent === '\t' ? 1 : indent.length,
    indent_char: indent.charAt(0),
    // Không tự ngắt dòng dài: chỗ ngắt có thể rơi vào giữa một câu.
    wrap_line_length: 0,
    max_preserve_newlines: 2,
    end_with_newline: false,
  };
  const run = { html: beautify.html, css: beautify.css, javascript: beautify.js }[kind as 'html'];
  try {
    self.postMessage(run(text, options));
  } catch {
    self.postMessage(null);
  }
};
