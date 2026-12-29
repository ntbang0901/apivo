import type { StreamParser } from '@codemirror/language';
import type { Extension } from '@codemirror/state';

/** CodeMirror's legacy highlighter: reads line by line and builds no syntax tree. */
const stream = async (parser: Promise<StreamParser<unknown>>): Promise<Extension> => {
  const { StreamLanguage } = await import('@codemirror/language');
  return StreamLanguage.define(await parser);
};
const clike = () => import('@codemirror/legacy-modes/mode/clike');

/** Each language is loaded only when someone needs it. */
const LOADERS = {
  json: async () => (await import('@codemirror/lang-json')).json(),
  xml: async () => (await import('@codemirror/lang-xml')).xml(),
  html: async () => (await import('@codemirror/lang-html')).html(),
  javascript: async () => (await import('@codemirror/lang-javascript')).javascript(),
  css: async () => (await import('@codemirror/lang-css')).css(),
  graphql: async () => (await import('cm6-graphql')).graphql(),
  markdown: async () => (await import('@codemirror/lang-markdown')).markdown(),
  yaml: async () => (await import('@codemirror/lang-yaml')).yaml(),
  sql: async () => (await import('@codemirror/lang-sql')).sql(),
  shell: () => stream(import('@codemirror/legacy-modes/mode/shell').then((mode) => mode.shell)),
  http: () => stream(import('@codemirror/legacy-modes/mode/http').then((mode) => mode.http)),
  c: () => stream(clike().then((mode) => mode.c)),
  csharp: () => stream(clike().then((mode) => mode.csharp)),
  dart: () => stream(clike().then((mode) => mode.dart)),
  java: () => stream(clike().then((mode) => mode.java)),
  kotlin: () => stream(clike().then((mode) => mode.kotlin)),
  objectivec: () => stream(clike().then((mode) => mode.objectiveC)),
  php: () => stream(import('./php').then((mode) => mode.php)),
  go: () => stream(import('@codemirror/legacy-modes/mode/go').then((mode) => mode.go)),
  ocaml: () => stream(import('@codemirror/legacy-modes/mode/mllike').then((mode) => mode.oCaml)),
  powershell: () =>
    stream(import('@codemirror/legacy-modes/mode/powershell').then((mode) => mode.powerShell)),
  python: () => stream(import('@codemirror/legacy-modes/mode/python').then((mode) => mode.python)),
  r: () => stream(import('@codemirror/legacy-modes/mode/r').then((mode) => mode.r)),
  ruby: () => stream(import('@codemirror/legacy-modes/mode/ruby').then((mode) => mode.ruby)),
  rust: () => stream(import('@codemirror/legacy-modes/mode/rust').then((mode) => mode.rust)),
  swift: () => stream(import('@codemirror/legacy-modes/mode/swift').then((mode) => mode.swift)),
  text: async () => [],
} satisfies Record<string, () => Promise<Extension>>;

export type CodeLanguage = keyof typeof LOADERS;

/** A name set by the engine can be newer than the interface; then the text is left plain. */
export const languageNamed = (name: string): CodeLanguage =>
  Object.hasOwn(LOADERS, name) ? (name as CodeLanguage) : 'text';

const loaded = new Map<CodeLanguage, Extension>([['text', []]]);

/** Returns at once if already loaded, so an editor opened again does not flash from plain to colored. */
export const readyLanguage = (language: CodeLanguage) => loaded.get(language);

export async function loadLanguage(language: CodeLanguage): Promise<Extension> {
  const extension = loaded.get(language) ?? (await LOADERS[language]());
  loaded.set(language, extension);
  return extension;
}
