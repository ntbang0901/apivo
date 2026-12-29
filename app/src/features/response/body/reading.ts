import { indentOf } from '@/editor/indent';
import { loadLanguage } from '@/editor/languages';
import type { AppSettings, ContentKind, ResponseView, SendReport, ViewOf } from '@/engine/api';
import { recall } from '@/state/memory';
import { openSection } from '@/state/sections';
import { useSettings } from '@/state/settings';
import { expectBody } from './bodyCache';
import { type FilterLanguage, guessLanguage } from './filter/suggest';
import { firstMode, isEncoded, isJson, languageOf, type Mode, modesFor } from './kinds';
import { type Expression, type Look, lookKey, type Tools, toolsOf } from './state';
import { readAhead, type Wanted } from './useBody';

type Indent = ReturnType<typeof indentOf>;

interface Choices {
  look: Look;
  tools: Tools;
  /** The content type the app detects, when the user did not choose. */
  detected: ContentKind;
  /** This content can be previewed, for example JSON shaped like a table. */
  hasPreview: boolean;
}

interface Reading {
  kind: ContentKind;
  isMarkup: boolean;
  modes: Mode[];
  mode: Mode;
  language: FilterLanguage;
  filter: Expression | null;
}

export const familyOf = ({ language }: Expression) => (language === 'xpath' ? 'xpath' : 'json');

/** How the body will be viewed, by content type and what the user chose. */
export function readingOf({ look, tools, detected, hasPreview }: Choices): Reading {
  const kind = look.kind ?? detected;
  const isMarkup = kind === 'html' || kind === 'xml';
  const modes = modesFor(kind, hasPreview);
  // An old choice may belong to another content type, and whether there is a table is only known after
  // reading the body.
  const mode =
    look.mode && (modes.includes(look.mode) || isEncoded(look.mode)) ? look.mode : firstMode(kind);
  const language = isMarkup ? 'xpath' : (tools.language ?? guessLanguage(tools.draft));
  const fits =
    tools.filter &&
    !isEncoded(mode) &&
    (isMarkup ? 'xpath' : 'json') === familyOf(tools.filter) &&
    (isMarkup || isJson(kind));
  return { kind, isMarkup, modes, mode, language, filter: fits ? tools.filter : null };
}

export const baseOf = (
  id: string,
  { headers }: ResponseView,
  look: Look,
  jsonFirst: boolean,
): ViewOf => ({
  id,
  contentType: headers.find(({ name }) => name.toLowerCase() === 'content-type')?.value ?? '',
  jsonFirst,
  ...(look.kind ? { kind: look.kind } : {}),
  ...(look.charset ? { charset: look.charset } : {}),
});

export const wantedOf = (base: ViewOf, { mode, filter }: Reading, indent: Indent): Wanted => ({
  view: {
    ...base,
    ...(mode === 'pretty' ? { indent } : {}),
    ...(mode === 'base64' ? { base64: true } : {}),
    ...(filter && filter.language !== 'xpath'
      ? { filter: { language: filter.language, text: filter.text } }
      : {}),
  },
  xpath: filter?.language === 'xpath' ? filter.text : null,
});

const KEPT = 8;
const kinds = new Map<string, ContentKind>();

/** This response's content type, once the body was read ahead. The server header may say otherwise. */
export const kindAhead = (report: string): ContentKind | undefined => kinds.get(report);

function rememberKind(report: string, kind: ContentKind): void {
  kinds.delete(report);
  kinds.set(report, kind);
  if (kinds.size > KEPT) kinds.delete(kinds.keys().next().value ?? '');
}

/** Must produce exactly the view the body pane will ask for when it opens, or reading ahead is wasted. */
export async function readBodyAhead(
  id: string,
  { id: name, response }: SendReport,
  { editor, response: how }: AppSettings = useSettings.getState(),
): Promise<void> {
  const section = openSection('response', id);
  if (!response?.size || (section && section !== 'body')) return;
  const look = recall<Look>(lookKey(id), {});
  expectBody(name, id);
  const tools = toolsOf(id);
  const base = baseOf(name, response, look, how.jsonFirst);
  const read = (detected: ContentKind) => {
    const hasPreview = tools.hasPreview === true;
    const reading = readingOf({ look, tools, detected, hasPreview });
    return readAhead(wantedOf(base, reading, indentOf(editor)));
  };
  let { info } = await read(response.language);
  if (info.detected !== response.language) ({ info } = await read(info.detected));
  rememberKind(name, info.detected);
  await loadLanguage(languageOf(info.kind));
}
