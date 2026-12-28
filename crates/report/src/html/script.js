'use strict';

const { runs, items } = JSON.parse(document.getElementById('data').textContent);
const byId = (id) => document.getElementById(id);
const PAGE = 200;
const RESULTS = {
  passed: ['✓', 'passed'],
  failed: ['✗', 'failed'],
  skipped: ['○', 'skipped'],
  preview: ['○', 'not sent'],
};
const STEPS = [
  ['dns', 'DNS'],
  ['tcp', 'connect'],
  ['tls', 'TLS'],
  ['send', 'send'],
  ['wait', 'wait'],
  ['download', 'download'],
];
const SOURCES = { request: '', login: 'Login', script: 'Sent by script', nested: 'runRequest' };

// Text from the collection and the server only enters the page as text, never as HTML.
function el(tag, props, ...children) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(props ?? {})) {
    if (key in node) node[key] = value;
    else node.setAttribute(key, value);
  }
  node.append(...children.flat().filter((child) => child != null));
  return node;
}

function short(value, digits) {
  return String(Number(value.toFixed(digits)));
}

function time(ms) {
  if (ms < 9.95) return short(ms, 1) + ' ms';
  if (ms < 999.5) return ms.toFixed(0) + ' ms';
  if (ms < 59995) return short(ms / 1000, 2) + ' s';
  const seconds = Math.round(ms / 1000);
  return Math.floor(seconds / 60) + ' min ' + (seconds % 60) + ' s';
}

function size(bytes) {
  if (bytes < 1000) return bytes + ' B';
  let unit = 'B';
  for (const next of ['KB', 'MB', 'GB']) {
    if (bytes < 999.95) break;
    bytes /= 1000;
    unit = next;
  }
  return short(bytes, 1) + ' ' + unit;
}

// Only adds whitespace instead of parsing and reserializing, so big and decimal numbers keep every digit.
function pretty(text) {
  try {
    JSON.parse(text);
  } catch {
    return text;
  }
  const tokens = text.match(/"(?:[^"\\]|\\.)*"|[{}[\],:]|[^\s{}[\],:"]+/g) ?? [];
  let depth = 0;
  let out = '';
  const line = () => '\n' + '  '.repeat(depth);
  tokens.forEach((token, at) => {
    const closes = tokens[at + 1] === '}' || tokens[at + 1] === ']';
    if (token === '{' || token === '[') {
      depth += 1;
      out += token + (closes ? '' : line());
    } else if (token === '}' || token === ']') {
      depth -= 1;
      const opened = tokens[at - 1] === '{' || tokens[at - 1] === '[';
      out += (opened ? '' : line()) + token;
    } else if (token === ',') {
      out += ',' + line();
    } else {
      out += token === ':' ? ': ' : token;
    }
  });
  return out;
}

const mark = (result) =>
  el('span', { className: 'mark ' + result, title: RESULTS[result][1] }, RESULTS[result][0]);

const lastHop = (item) => {
  const sent = item.traffic.filter((trip) => trip.source === 'request').at(-1);
  return sent?.hops.at(-1);
};
const total = (item) => {
  const sent = item.traffic.filter((trip) => trip.source === 'request').at(-1);
  return sent ? sent.hops.reduce((sum, hop) => sum + hop.timings.total, 0) : 0;
};
const slowest = items.reduce((most, item) => Math.max(most, total(item)), 0) || 1;

// Math.max(...longList) overflows the browser's stack.
const larger = (a, b) => (a > b ? a : b);
const smaller = (a, b) => (a < b ? a : b);

function sendOf(failure) {
  return (failure.phase === 'test' ? 'Test script' : 'Pre-request script') + ' sending ' + failure.request;
}

function reason(item) {
  const test = item.tests.find((one) => one.status === 'failed');
  if (item.error) return item.error;
  if (test) return test.name + ': ' + test.error.message;
  const send = item.sendFailures[0];
  if (send) return sendOf(send) + ': ' + send.message;
  const script = item.scriptErrors[0];
  return script ? script.name + ': ' + script.message : null;
}

function row(item) {
  const hop = lastHop(item);
  const response = hop?.response;
  const spent = total(item);
  const counted = item.tests.filter((test) => test.status !== 'skipped');
  const passed = counted.filter((test) => test.status === 'passed').length;
  const folders = item.parents.slice(runs.length > 1 ? 0 : 1).join(' / ');
  const place = [folders, item.iteration > 0 ? 'iteration ' + (item.iteration + 1) : ''];
  const why = reason(item);

  const track = el('span', { className: 'track' });
  if (hop) {
    const bar = el('i');
    bar.style.width = (spent / slowest) * 100 + '%';
    track.append(bar);
  }
  const status = response?.status;
  const tone = status >= 400 ? ' bad' : status >= 200 && status < 300 ? ' good' : '';
  const summary = el(
    'summary',
    null,
    mark(item.result),
    el(
      'span',
      { className: 'name' },
      el('b', null, item.name),
      el('small', null, place.filter(Boolean).join(' · ')),
      why ? el('small', null, why) : null,
    ),
    el('span', { className: 'method' }, hop?.request.method ?? ''),
    el('span', { className: 'code' }, status ? [el('i', { className: 'dot' + tone }), String(status)] : ''),
    el('span', { className: 'time', title: hop ? steps(hop.timings) : '' }, track, el('b', null, hop ? time(spent) : '')),
    el('span', { className: 'size' }, response ? size(response.bodyBytes) : ''),
    el('span', { className: 'tests', title: 'tests passed / total tests' }, counted.length ? passed + '/' + counted.length : ''),
  );
  const node = el('details', { className: 'item' }, summary);
  // Details are only built when opened, so a page with thousands of requests stays light.
  node.addEventListener('toggle', () => {
    if (node.open && node.children.length === 1) node.append(details(item));
  });
  return node;
}

const known = (timings) => STEPS.filter(([key]) => timings[key] != null);
const steps = (timings) => known(timings).map(([key, name]) => name + ' ' + time(timings[key])).join(', ');

function problem(error) {
  const text = error.stack?.includes(error.message) ? error.stack : error.name + ': ' + error.message + '\n' + (error.stack ?? '');
  return el('pre', null, text.trim());
}

function section(title, lines) {
  return lines.length ? [el('h3', null, title), el('ul', { className: 'lines' }, lines.map((line) => el('li', null, line)))] : [];
}

function details(item) {
  return el(
    'div',
    { className: 'more' },
    section('Tests', item.tests.map((test) => [mark(test.status), ' ' + test.name, test.error ? problem(test.error) : null])),
    section('Script errors', item.scriptErrors.map((error) => [(error.phase === 'test' ? 'Test script of ' : 'Pre-request script of ') + error.owner, problem(error)])),
    section('Failed script requests', item.sendFailures.map((failure) => [sendOf(failure), el('pre', null, failure.message)])),
    section('Warnings', item.warnings.map((text) => [text])),
    section('Console', item.console.map((line) => [el('span', { className: 'level' }, line.level), line.text])),
    item.traffic.flatMap(trip),
  );
}

function trip({ source, error, hops }) {
  const parts = hops.map((hop) => {
    const { request, response, timings } = hop;
    const label = SOURCES[source] ? SOURCES[source] + ': ' : '';
    const answer = response ? ' → ' + response.status + ' ' + response.reason : '';
    const bar = el('div', { className: 'steps', role: 'img', 'aria-label': steps(timings) });
    const legend = el('div', { className: 'legend' });
    STEPS.forEach(([key, name], at) => {
      if (timings[key] == null) return;
      const color = 'var(--step-' + (at + 1) + ')';
      const part = el('i', { title: name + ' ' + time(timings[key]) });
      part.style.background = color;
      part.style.flexGrow = timings[key];
      bar.append(part);
      const swatch = el('i');
      swatch.style.background = color;
      legend.append(el('span', null, swatch, name + ' ' + time(timings[key])));
    });
    return el(
      'div',
      { className: 'trip' },
      el('p', null, label + request.method + ' ' + request.url + answer),
      bar,
      legend,
      el('div', { className: 'sides' }, side('Request', request.headers, request.body), response ? side('Response', response.headers, [response.body]) : null),
    );
  });
  return error ? [...parts, el('p', null, mark('failed'), ' ' + error.message)] : parts;
}

function side(title, headers, body) {
  const rows = headers.map(([name, value]) => el('tr', null, el('td', null, name), el('td', null, value)));
  const parts = body.filter((part) => part.text !== '');
  return el(
    'div',
    null,
    el('h3', null, title),
    el('table', { className: 'headers' }, el('tbody', null, rows)),
    parts.length ? el('pre', { className: 'content', tabIndex: 0 }, parts.map(content).join('')) : null,
  );
}

function content(part) {
  if (part.file) return '(file ' + part.file + ', ' + size(part.size) + ')';
  if (part.omitted) return '(binary, ' + part.omitted + ')';
  const cut = part.cut ? '\n… ' + size(part.cut) + ' more left out of the report' : '';
  return (part.text != null ? pretty(part.text) : '(binary, base64)\n' + part.base64) + cut;
}

const state = { kind: 'all', round: '', run: '', text: '', limit: PAGE };
const KINDS = {
  all: ['All', () => true],
  failed: ['Failed', (item) => item.result === 'failed'],
  noted: ['With warnings', (item) => item.warnings.length > 0],
};

function matches(item) {
  if (state.round !== '' && item.iteration !== Number(state.round)) return false;
  if (state.run !== '' && item.run !== Number(state.run)) return false;
  if (!state.text) return true;
  const urls = item.traffic.flatMap((trip) => trip.hops.map((hop) => hop.request.url));
  const words = [...item.parents, item.name, ...item.tests.map((test) => test.name), ...urls];
  return words.join('\n').toLowerCase().includes(state.text.toLowerCase());
}

function show() {
  const found = items.filter(matches);
  const visible = found.filter(KINDS[state.kind][1]);
  byId('kinds').replaceChildren(
    ...Object.entries(KINDS)
      .filter(([kind, [, test]]) => kind === 'all' || items.some(test))
      .map(([kind, [name, test]]) => {
        const button = el('button', { type: 'button', 'aria-pressed': kind === state.kind }, name + ' ' + found.filter(test).length);
        button.addEventListener('click', () => choose({ kind }));
        return button;
      }),
  );
  byId('count').textContent = visible.length ? '' : 'No requests match the filters.';
  byId('list').replaceChildren(...visible.slice(0, state.limit).map(row));
  byId('more').hidden = visible.length <= state.limit;
  byId('more').textContent = 'Show more (' + (visible.length - state.limit) + ' remaining)';
}

function choose(change) {
  Object.assign(state, { limit: PAGE }, change);
  show();
}

function options(select, label, names) {
  byId(label).hidden = names.length < 2;
  byId(select).append(el('option', { value: '' }, 'all'));
  names.forEach((name, at) => byId(select).append(el('option', { value: String(at) }, name)));
  byId(select).addEventListener('change', (event) => choose({ [select]: event.target.value }));
}

function figure(name, value, note, failed) {
  return el('div', { className: 'figure' }, el('span', null, name), el('b', null, value), el('span', null, failed ? mark('failed') : null, note));
}

function start() {
  const sum = (key) => runs.reduce((all, run) => all + run[key], 0);
  const broken = sum('failures');
  const cutOff = runs.map((run) => run.cutOff).filter(Boolean);
  const names = runs.map((run) => run.name).join(', ');
  document.title = names + ' · %APP_NAME%';
  byId('title').append(mark(broken || cutOff.length ? 'failed' : 'passed'), ' ' + names);
  const environments = [...new Set(runs.map((run) => run.environment).filter(Boolean))];
  byId('about').textContent = [
    new Date(runs[0].startedAt).toLocaleString('en-US'),
    environments.length ? 'environment ' + environments.join(', ') : '',
    runs.some((run) => run.end === 'stoppedOnFailure') ? 'stopped at the first failure' : '',
    ...cutOff,
  ].filter(Boolean).join(' · ');

  const notes = (failed, skipped) =>
    [failed ? failed + ' failed' : 'none failed', skipped ? skipped + ' skipped' : ''].filter(Boolean).join(', ');
  const times = items.filter((item) => lastHop(item)?.response).map(total);
  const average = times.reduce((all, one) => all + one, 0) / (times.length || 1);
  byId('figures').append(
    figure('Requests', String(sum('requests')), notes(sum('requestsFailed'), sum('requestsSkipped')), sum('requestsFailed')),
    figure('Tests', String(sum('tests')), notes(sum('testsFailed'), sum('testsSkipped')), sum('testsFailed')),
    figure('Average response time', times.length ? time(average) : '–', times.length ? time(times.reduce(smaller)) + ' to ' + time(times.reduce(larger)) : 'no responses yet'),
    figure('Run duration', time(sum('elapsed')), size(sum('received')) + ' received'),
  );
  const rounds = items.map((item) => item.iteration + 1).reduce(larger, 1);
  options('round', 'round-label', Array.from({ length: rounds }, (_, at) => String(at + 1)));
  options('run', 'run-label', runs.map((run) => run.name));
  byId('search').addEventListener('input', (event) => choose({ text: event.target.value.trim() }));
  byId('filters').addEventListener('submit', (event) => event.preventDefault());
  byId('more').addEventListener('click', () => choose({ limit: state.limit + PAGE }));
  show();
}

start();
