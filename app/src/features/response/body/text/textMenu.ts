import type { EditorView } from '@codemirror/view';
import { Copy, ListChecks } from 'lucide-react';
import type { MouseEvent } from 'react';
import { transformItems } from '@/editor/selectionMenu';
import { addChecks, checkOfValue, jsonCheck } from '@/features/parts/checks';
import { jsonPath } from '@/features/parts/jsonPath';
import { keepInVault } from '@/features/parts/keepInVault';
import { responseRef } from '@/features/parts/responseRef';
import { saveToVariable } from '@/features/parts/SaveValue';
import { t } from '@/i18n';
import { docOf } from '@/state/docs';
import { requestOf } from '@/state/send';
import { nodeOf } from '@/state/tree';
import { copyText } from '@/ui/copy';
import type { MenuEntry } from '@/ui/Menu';
import { toast, toastError } from '@/ui/toast';
import { openLink } from '../openLink';
import { changeTools, openTool } from '../state';
import type { Body } from '../useBody';
import { lastName } from '../value/path';
import { readValue, type Value } from '../value/read';
import type { Place } from './TextPane';
import { linkAt } from './viewer';

export interface Pointed {
  place: Place;
  link: string | undefined;
  selection: string;
}

/** What is under the mouse. Clicking outside the selection moves the cursor there. */
export function pointAt(view: EditorView | null, event: MouseEvent): Pointed | null {
  const at = view?.posAtCoords({ x: event.clientX, y: event.clientY }, false);
  if (!view || at === undefined) return null;
  const { from, to } = view.state.selection.main;
  const isInside = from < to && at >= from && at <= to;
  if (!isInside) view.dispatch({ selection: { anchor: at } });
  return pointedAt(view, at);
}

/** What is at a place in the text, by default the cursor, with the selected text. */
export function pointedAt(view: EditorView, at = view.state.selection.main.head): Pointed {
  const { doc, selection } = view.state;
  const line = doc.lineAt(at);
  return {
    place: { line: line.number, column: at - line.from },
    link: linkAt(view, at)?.url,
    selection: view.state.sliceDoc(selection.main.from, selection.main.to),
  };
}

/** Only HTTP requests have scripts to add checks, and responses for other requests to take values from. */
function isHttp(id: string): boolean {
  const item = requestOf(id);
  const kind = docOf(item)?.doc.kind ?? nodeOf(item)?.kind;
  return kind === undefined || kind === 'request';
}

/** Reads the value at a place and acts on it, telling the user when it cannot be read. */
export function valueWork(id: string, body: Body, place: Place) {
  const withValue = (run: (value: Value) => unknown) => async () => {
    try {
      const value = await readValue(body.wanted.view, place);
      if (value) await run(value);
      else toast(t('There is no value here'));
    } catch (error) {
      toastError(t("Couldn't read this value"), error);
    }
  };
  const withPath = (run: (path: NonNullable<Value['path']>, raw: string) => unknown) =>
    withValue(({ path, raw }) =>
      path
        ? run(path, raw)
        : toast(t('This value was computed by the filter, so it has no path in the response')),
    );
  return {
    withValue,
    withPath,
    copyValue: withValue(({ text }) => copyText(text)),
    copyPath: withPath((path) => copyText(jsonPath(path))),
    saveToVariable: withValue(({ path, text }) =>
      saveToVariable({ id: requestOf(id), name: lastName(path ?? []), value: text }),
    ),
  };
}

/** Actions on a JSON value. */
function valueMenu(id: string, body: Body, place: Place): MenuEntry[] {
  const { hasPaths, kind } = body.info;
  // Only requests already in the tree can be referred to by name from other requests.
  const saved = kind === 'json' && isHttp(id) ? nodeOf(requestOf(id)) : undefined;
  const work = valueWork(id, body, place);
  const { withValue, withPath } = work;
  return [
    { label: t('Copy value'), icon: Copy, onSelect: work.copyValue },
    hasPaths && { label: t('Copy path'), onSelect: work.copyPath },
    hasPaths &&
      saved && {
        label: t('Copy a variable that reads this value'),
        onSelect: withPath((path) => {
          const text = responseRef(saved, jsonPath(path));
          if (!text)
            return toast(t('The path contains braces, so it cannot be written inside {{ }}.'));
          return copyText(
            text,
            t('Copied'),
            t(
              'Paste it into another request and the app takes this value from the latest response.',
            ),
          );
        }),
      },
    hasPaths && {
      label: t('Filter by this path'),
      onSelect: withPath((path) => {
        const filter = { language: 'jsonpath' as const, text: jsonPath(path) };
        changeTools(id, { draft: filter.text, language: null, filter });
        openTool(id, 'filterOpen');
      }),
    },
    '-',
    { label: t('Save to variable…'), onSelect: work.saveToVariable },
    {
      label: t('Move to the vault…'),
      onSelect: withValue(({ path, text }) =>
        keepInVault({ name: lastName(path ?? []), value: text }),
      ),
    },
    // The Checks table reads the body by JSONPath, so only for JSON bodies.
    hasPaths && kind === 'json' && '-',
    hasPaths &&
      kind === 'json' &&
      isHttp(id) && {
        label: t('Check this value'),
        icon: ListChecks,
        onSelect: withPath((path, raw) => {
          const { row, onlyKind } = checkOfValue(path, raw);
          const note = onlyKind
            ? t(
                'It only checks the data type, because the value is too long or looks like a secret.',
              )
            : undefined;
          return addChecks(id, [row], note);
        }),
      },
    hasPaths &&
      kind === 'json' &&
      isHttp(id) && {
        label: t('Check this field is always there'),
        onSelect: withPath((path) => addChecks(id, [jsonCheck(jsonPath(path), 'exists')])),
      },
  ];
}

/** Selecting part of a JSON value, the value's name is also a sensible name for that part. */
async function nameOfSelection(body: Body, isJson: boolean, { place }: Pointed): Promise<string> {
  const value = isJson ? await readValue(body.wanted.view, place).catch(() => null) : null;
  return lastName(value?.path ?? []);
}

export function textMenu(id: string, body: Body, isJson: boolean, pointed: Pointed): MenuEntry[] {
  const { place, link, selection } = pointed;
  const withName = (run: (name: string) => unknown) => async () =>
    void run(await nameOfSelection(body, isJson, pointed));
  return [
    selection !== '' && {
      label: t('Copy selection'),
      icon: Copy,
      onSelect: () => void copyText(selection),
    },
    selection !== '' && {
      label: t('Save selection to variable…'),
      onSelect: withName((name) => saveToVariable({ id: requestOf(id), name, value: selection })),
    },
    selection !== '' && {
      label: t('Move the selection to the vault…'),
      onSelect: withName((name) => keepInVault({ name, value: selection })),
    },
    ...(selection === '' ? [] : transformItems(selection)),
    selection !== '' && (isJson || link !== undefined) && '-',
    link !== undefined && {
      label: t('Open link as a new request'),
      onSelect: () => void openLink(id, link),
    },
    link !== undefined && { label: t('Copy link'), onSelect: () => void copyText(link) },
    link !== undefined && isJson && '-',
    ...(isJson ? valueMenu(id, body, place) : []),
  ];
}
