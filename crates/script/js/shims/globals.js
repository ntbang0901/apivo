// Packages written for Node use `process` and `Buffer` directly. build.mjs injects this into them.
import process from 'process/browser.js';
import { Buffer } from 'buffer/';

export { process, Buffer };
