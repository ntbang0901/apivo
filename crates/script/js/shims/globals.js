// Các gói viết cho Node dùng thẳng `process` và `Buffer`. build.mjs chèn bản này vào các gói đó.
import process from 'process/browser.js';
import { Buffer } from 'buffer/';

export { process, Buffer };
