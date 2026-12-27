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

/** Thứ đang nằm dưới chuột. Bấm ra ngoài vùng chọn thì con trỏ tới chỗ vừa bấm. */
export function pointAt(view: EditorView | null, event: MouseEvent): Pointed | null {
  const at = view?.posAtCoords({ x: event.clientX, y: event.clientY }, false);
  if (!view || at === undefined) return null;
  const { from, to } = view.state.selection.main;
  const isInside = from < to && at >= from && at <= to;
  if (!isInside) view.dispatch({ selection: { anchor: at } });
  return pointedAt(view, at);
}

/** Thứ ở một chỗ trong chữ, mặc định là chỗ con trỏ, kèm chữ đang chọn. */
export function pointedAt(view: EditorView, at = view.state.selection.main.head): Pointed {
  const { doc, selection } = view.state;
  const line = doc.lineAt(at);
  return {
    place: { line: line.number, column: at - line.from },
    link: linkAt(view, at)?.url,
    selection: view.state.sliceDoc(selection.main.from, selection.main.to),
  };
}

/** Chỉ request HTTP có script để thêm phép kiểm, và response để request khác lấy giá trị. */
function isHttp(id: string): boolean {
  const item = requestOf(id);
  const kind = docOf(item)?.doc.kind ?? nodeOf(item)?.kind;
  return kind === undefined || kind === 'request';
}

/** Đọc giá trị ở một chỗ rồi làm một việc với nó, báo cho người dùng khi không đọc được. */
export function valueWork(id: string, body: Body, place: Place) {
  const withValue = (run: (value: Value) => unknown) => async () => {
    try {
      const value = await readValue(body.wanted.view, place);
      if (value) await run(value);
      else toast(t('Không có giá trị nào ở chỗ này'));
    } catch (error) {
      toastError(t('Chưa đọc được giá trị này'), error);
    }
  };
  const withPath = (run: (path: NonNullable<Value['path']>, raw: string) => unknown) =>
    withValue(({ path, raw }) =>
      path
        ? run(path, raw)
        : toast(t('Giá trị này do bộ lọc tính ra nên không có đường dẫn trong response')),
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

/** Những việc làm được với một giá trị JSON. */
function valueMenu(id: string, body: Body, place: Place): MenuEntry[] {
  const { hasPaths, kind } = body.info;
  // Chỉ request đã nằm trong cây mới gọi tên được từ request khác.
  const saved = kind === 'json' && isHttp(id) ? nodeOf(requestOf(id)) : undefined;
  const work = valueWork(id, body, place);
  const { withValue, withPath } = work;
  return [
    { label: t('Chép giá trị'), icon: Copy, onSelect: work.copyValue },
    hasPaths && { label: t('Chép đường dẫn'), onSelect: work.copyPath },
    hasPaths &&
      saved && {
        label: t('Chép biến lấy giá trị này'),
        onSelect: withPath((path) => {
          const text = responseRef(saved, jsonPath(path));
          if (!text)
            return toast(t('Đường dẫn có dấu ngoặc nhọn nên không viết được trong {{ }}.'));
          return copyText(
            text,
            t('Đã sao chép'),
            t('Dán vào request khác, app sẽ lấy giá trị này từ response mới nhất.'),
          );
        }),
      },
    hasPaths && {
      label: t('Lọc theo đường dẫn này'),
      onSelect: withPath((path) => {
        const filter = { language: 'jsonpath' as const, text: jsonPath(path) };
        changeTools(id, { draft: filter.text, language: null, filter });
        openTool(id, 'filterOpen');
      }),
    },
    '-',
    { label: t('Lưu vào biến…'), onSelect: work.saveToVariable },
    {
      label: t('Cất vào két…'),
      onSelect: withValue(({ path, text }) =>
        keepInVault({ name: lastName(path ?? []), value: text }),
      ),
    },
    // Bảng kiểm tra đọc body bằng JSONPath, nên chỉ có ở body JSON.
    hasPaths && kind === 'json' && '-',
    hasPaths &&
      kind === 'json' &&
      isHttp(id) && {
        label: t('Kiểm tra giá trị này'),
        icon: ListChecks,
        onSelect: withPath((path, raw) => {
          const { row, onlyKind } = checkOfValue(path, raw);
          const note = onlyKind
            ? t('Chỉ kiểm tra kiểu dữ liệu, vì giá trị quá dài hoặc trông như bí mật.')
            : undefined;
          return addChecks(id, [row], note);
        }),
      },
    hasPaths &&
      kind === 'json' &&
      isHttp(id) && {
        label: t('Kiểm tra trường này luôn có'),
        onSelect: withPath((path) => addChecks(id, [jsonCheck(jsonPath(path), 'exists')])),
      },
  ];
}

/** Chọn một phần của giá trị JSON thì tên của giá trị đó cũng là tên hợp lý cho phần ấy. */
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
      label: t('Chép đoạn đang chọn'),
      icon: Copy,
      onSelect: () => void copyText(selection),
    },
    selection !== '' && {
      label: t('Lưu đoạn đang chọn vào biến…'),
      onSelect: withName((name) => saveToVariable({ id: requestOf(id), name, value: selection })),
    },
    selection !== '' && {
      label: t('Cất đoạn đang chọn vào két…'),
      onSelect: withName((name) => keepInVault({ name, value: selection })),
    },
    ...(selection === '' ? [] : transformItems(selection)),
    selection !== '' && (isJson || link !== undefined) && '-',
    link !== undefined && {
      label: t('Mở link thành request mới'),
      onSelect: () => void openLink(id, link),
    },
    link !== undefined && { label: t('Chép link'), onSelect: () => void copyText(link) },
    link !== undefined && isJson && '-',
    ...(isJson ? valueMenu(id, body, place) : []),
  ];
}
