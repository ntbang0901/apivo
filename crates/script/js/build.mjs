// Bundles the libraries scripts load with require() into js/vendor, along with the license file.
// Usage: cd crates/script/js && npm ci && node build.mjs
import { build } from 'esbuild';
import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createContext, runInContext } from 'node:vm';

const root = dirname(fileURLToPath(import.meta.url));
const out = join(root, 'vendor');

// File name in js/vendor -> package name to require.
const libraries = {
  ajv: 'ajv',
  backbone: 'backbone',
  chai: 'chai',
  cheerio: 'cheerio',
  'crypto-js': join(root, 'shims/crypto-js.cjs'),
  'csv-parse': 'csv-parse/lib/sync',
  lodash: 'lodash',
  lodash3: 'lodash3',
  moment: 'moment',
  sugar: 'sugar',
  tv4: 'tv4',
  xml2js: 'xml2js',
};

// Only these packages need `process` and `Buffer`. Injecting them everywhere adds about 30 KB to each.
const nodeOnly = new Set(['cheerio', 'csv-parse', 'xml2js']);

const alias = {
  buffer: 'buffer/',
  domutils: join(root, 'shims/domutils.cjs'),
  events: 'events/',
  // The Node build takes the function from `util`, which here takes it from this very package and gets an empty object.
  inherits: 'inherits/inherits_browser.js',
  'nth-check': join(root, 'shims/nth-check.cjs'),
  stream: 'stream-browserify',
  string_decoder: 'string_decoder/',
  timers: join(root, 'shims/timers.js'),
  util: 'util/',
};

// SugarJS is written for sloppy mode, while modules here run in strict mode. It also calls the `map` it overrode, but
// js/src/sugar.js puts the original `map` back.
const sugarPatches = [
  ['if(this.btoa)', 'if(globalThis.btoa)'],
  ['btoa = this.btoa;', 'btoa = globalThis.btoa;'],
  ['atob = this.atob;', 'atob = globalThis.atob;'],
  ['    match = str.match(/^(', '    var match = str.match(/^('],
  ['var arr = map ? this.map(map) : this;', 'var arr = map ? this.map(function(el, i, all) { return transformArgument(el, map, all, [el, i, all]); }) : this;'],
];

// The number pattern of `auto_parse` backtracks quadratically on a long run of digits. This one matches the same text.
// The release that fixes it also changes what scripts get back.
const csvPatches = [['/^(\\-|\\+)?([1-9]+[0-9]*)$/', '/^(\\-|\\+)?([1-9][0-9]*)$/']];

// Old scripts merge response bodies with the global `_`. Without these lines a key such as `__proto__` in the body changes
// every object of the run, and with it the requests later scripts send.
const lodash3Patches = [
  ['          srcValue = source[key];\n        }\n        if (isObjectLike', "          srcValue = source[key];\n        }\n        if (key === '__proto__') return;\n        if (isObjectLike"],
  ['function mergeDefaults(objectValue, sourceValue) {', "function mergeDefaults(objectValue, sourceValue, key) {\n      if (key === 'constructor' && typeof objectValue == 'function') return objectValue;"],
  ['        var key = path[index];\n        if (isObject(nested))', "        var key = path[index];\n        if (key === '__proto__' || (key === 'constructor' && path[index + 1] === 'prototype')) return object;\n        if (isObject(nested))"],
];

const patch = (library, filter, replacements) => ({
  name: `patch-${library}`,
  setup: ({ onLoad }) =>
    onLoad({ filter }, ({ path }) => {
      let contents = readFileSync(path, 'utf8');
      for (const [from, to] of replacements) {
        if (!contents.includes(from)) throw new Error(`${library} no longer has the line: ${from}`);
        contents = contents.replaceAll(from, () => to);
      }
      return { contents };
    }),
});
const patches = [
  patch('SugarJS', /sugar-full\.development\.js$/, sugarPatches),
  patch('csv-parse', /csv-parse[\\/]lib[\\/]index\.js$/, csvPatches),
  patch('lodash 3', /lodash3[\\/]index\.js$/, lodash3Patches),
];

rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });

const bundled = new Set();
for (const [file, name] of Object.entries(libraries)) {
  const result = await build({
    stdin: { contents: `module.exports = require(${JSON.stringify(name)});`, resolveDir: root },
    bundle: true,
    format: 'cjs',
    platform: 'neutral',
    mainFields: ['main'],
    minify: true,
    target: 'es2020',
    outfile: join(out, `${file}.js`),
    alias,
    inject: nodeOnly.has(file) ? [join(root, 'shims/globals.js')] : [],
    // Backbone asks for jQuery inside try/catch and works without it. underscore is provided by lodash, and
    // host:random-word by js/src/modules.js.
    external: ['jquery', 'underscore', 'host:random-word'],
    define: { 'process.env.NODE_ENV': '"production"', global: 'globalThis' },
    legalComments: 'none',
    metafile: true,
    plugins: patches,
    logLevel: 'error',
  });
  const [output] = Object.values(result.metafile.outputs);
  for (const [input, { bytesInOutput }] of Object.entries(output.inputs)) {
    const home = input.match(/^.*node_modules\/(?:@[^/]+\/)?[^/]+/)?.[0];
    // esbuild still lists files it loaded but kept nothing of.
    if (home && bytesInOutput) bundled.add(home);
  }
}

writeSugarNames();

// These packages say "BSD-like" or nothing in package.json, but their LICENSE files are clear.
const readByHand = { 'css-select': 'BSD-2-Clause', 'css-what': 'BSD-2-Clause', domutils: 'BSD-2-Clause', sugar: 'MIT' };
const allowed = /^(MIT|ISC|BSD-[23]-Clause|Apache-2\.0|0BSD|Unlicense|Public Domain)/;
const notices = [...bundled].sort().map((dir) => {
  const home = join(root, dir);
  const { name, version, license, licenses } = JSON.parse(readFileSync(join(home, 'package.json'), 'utf8'));
  const kind = readByHand[name] ?? [license ?? licenses].flat().map((l) => l?.type ?? l).join(' OR ');
  if (!allowed.test(kind ?? '')) throw new Error(`${name}@${version}: the license "${kind}" is not in the allowed list`);
  const file = readdirSync(home).find((f) => /^(licen[cs]e|copying)/i.test(f)) ?? readdirSync(home).find((f) => /^readme/i.test(f));
  // Some packages ship CRLF, which Git would rewrite in the committed file.
  let text = file ? readFileSync(join(home, file), 'utf8').replaceAll('\r\n', '\n').trim() : '(the package has no license file)';
  if (/^readme/i.test(file ?? '')) text = text.slice(Math.max(0, text.search(/^#*\s*licen[cs]e/im)));
  return `## ${name} ${version}\n\nLicense: ${kind}\n\n${text}\n`;
});
writeFileSync(
  join(out, 'LICENSES.md'),
  `# Licenses of the libraries in this folder\n\nThis file is generated by build.mjs.\n\n${notices.join('\n')}`,
);

/** The names of every method SugarJS adds to built-in classes, so js/src/sugar.js only loads the library when a script touches one. */
function writeSugarNames() {
  const read = `Object.fromEntries(['Array', 'Date', 'Function', 'Number', 'Object', 'RegExp', 'String'].map((name) =>
    [name, [Object.getOwnPropertyNames(globalThis[name]), Object.getOwnPropertyNames(globalThis[name].prototype)]]))`;
  const context = createContext({});
  const before = runInContext(read, context);
  runInContext(`(function (module) {${readFileSync(join(out, 'sugar.js'), 'utf8')}\n})({})`, context);
  const after = runInContext(read, context);
  const added = Object.entries(after).map(([name, lists]) => [name, lists.map((list, at) => list.filter((key) => !before[name][at].includes(key)).sort())]);
  writeFileSync(join(out, 'sugar-names.js'), `module.exports=${JSON.stringify(Object.fromEntries(added))};\n`);
}

console.log(`Bundled ${Object.keys(libraries).length} libraries, ${bundled.size} npm packages.`);
