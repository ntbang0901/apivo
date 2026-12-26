import type { EditorView } from '@codemirror/view';
import { Copy } from 'lucide-react';
import type { MouseEvent } from 'react';
import { t } from '@/i18n';
import { copyText } from '@/ui/copy';
import type { MenuEntry } from '@/ui/Menu';
import { toast, toastError } from '@/ui/toast';
import { openLink } from '../openLink';
import { changeTools, openTool } from '../state';
import type { Body } from '../useBody';
import { addCheck } from '../value/addCheck';
import { jsonPath, lastName } from '../value/path';
import { readValue, type Value } from '../value/read';
import { saveToVariable } from '../value/SaveValue';
import type { Place } from './TextPane';
import { linkAt } from './viewer';

export interface Pointed {
  place: Place;
  link: string | undefined;
  selection: string;
}

/** Thứ đang nằm dưới chuột, và chữ đang chọn nếu bấm vào trong vùng chọn. */
export function pointAt(view: EditorView | null, event: MouseEvent): Pointed | null {
  const at = view?.posAtCoords({ x: event.clientX, y: event.clientY }, false);
  if (!view || at === undefined) return null;
  const { state } = view;
  const { from, to } = state.selection.main;
  const isInside = from < to && at >= from && at <= to;
  if (!isInside) view.dispatch({ selection: { anchor: at } });
  const line = state.doc.lineAt(at);
  return {
    place: { line: line.number, column: at - line.from },
    link: linkAt(view, at)?.url,
    selection: isInside ? state.sliceDoc(from, to) : '',
  };
}

/** Những việc làm được với một giá trị JSON. */
export function valueMenu(id: string, body: Body, place: Place): MenuEntry[] {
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
  return [
    {
      label: t('Chép giá trị'),
      icon: Copy,
      onSelect: withValue(({ text }) => copyText(text)),
    },
    { label: t('Chép đường dẫn'), onSelect: withPath((path) => copyText(jsonPath(path))) },
    {
      label: t('Lọc theo đường dẫn này'),
      onSelect: withPath((path) => {
        const filter = { language: 'jsonpath' as const, text: jsonPath(path) };
        changeTools(id, { draft: filter.text, language: null, filter });
        openTool(id, 'filterOpen');
      }),
    },
    '-',
    {
      label: t('Lưu vào biến…'),
      onSelect: withValue(({ path, text }) =>
        saveToVariable({ id, name: lastName(path ?? []), value: text }),
      ),
    },
    {
      label: t('Thêm bước kiểm tra giá trị này'),
      onSelect: withPath((path, raw) => addCheck(id, path, raw)),
    },
  ];
}

export function textMenu(id: string, body: Body, isJson: boolean, pointed: Pointed): MenuEntry[] {
  const { place, link, selection } = pointed;
  return [
    selection !== '' && {
      label: t('Chép đoạn đang chọn'),
      icon: Copy,
      onSelect: () => void copyText(selection),
    },
    selection !== '' && {
      label: t('Lưu đoạn đang chọn vào biến…'),
      onSelect: () => void saveToVariable({ id, name: '', value: selection }),
    },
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
