import { EditorState } from '@codemirror/state';
import { EditorView } from '@codemirror/view';
import { useLayoutEffect, useRef } from 'react';
import { discard } from '@/editor/discard';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import type { Receiving } from '@/state/send';
import { useSettings } from '@/state/settings';
import { useWrap } from '../body/BodyBar';
import { useCodeLook } from '../body/text/codeLook';
import { reading, viewerExtensions } from '../body/text/viewer';
import { useReread } from '../useReread';
import styles from './LiveResponse.module.css';
import { leaveAt } from './place';

/** Cách đáy chừng này điểm ảnh vẫn tính là đang xem phần mới nhất. */
const NEAR_END = 24;

/** Một dòng rất dài chỉ được đo khi đã cuộn tới, nên phải cuộn theo chiều cao vừa đo được. */
export function toEnd(view: EditorView): void {
  view.requestMeasure({
    key: toEnd,
    read: () => view.scrollDOM.scrollHeight,
    write: (height) => {
      view.scrollDOM.scrollTop = height;
    },
  });
}

/** Chữ của phần đã nhận, tự cuộn theo tới khi người dùng cuộn lên đọc. */
export function LiveText({ receiving }: { receiving: Receiving }) {
  const box = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const read = useRef({ turn: 0, next: 0 });
  const follows = useRef(true);
  const look = useCodeLook();
  const [wrap] = useWrap();
  const lineNumbers = useSettings((settings) => settings.editor.lineNumbers);

  // biome-ignore lint/correctness/useExhaustiveDependencies: dựng một lần, chữ được nối thêm
  useLayoutEffect(() => {
    if (!box.current) return;
    const since = Date.now();
    let top = 0;
    const state = EditorState.create({
      extensions: [
        viewerExtensions(t('Body being received'), reading(wrap, lineNumbers)),
        EditorView.domEventHandlers({
          scroll: (_, { scrollDOM: { scrollTop, scrollHeight, clientHeight } }) => {
            // Chỉ người dùng mới cuộn lên. Chữ dài thêm thì đáy lùi xa mà chỗ đang xem đứng yên.
            if (scrollHeight - scrollTop - clientHeight < NEAR_END) follows.current = true;
            else if (scrollTop < top) follows.current = false;
            top = scrollTop;
          },
        }),
      ],
    });
    const made = new EditorView({ state, parent: box.current });
    view.current = made;
    read.current = { turn: 0, next: 0 };
    return () => {
      const place = follows.current ? 'end' : made.lineBlockAtHeight(top).from;
      leaveAt('text', receiving.id, place, since);
      discard(made);
      view.current = null;
    };
  }, []);

  useReread(receiving.id, `${receiving.turn} ${receiving.bytes}`, async () => {
    const now = read.current;
    for (let more = true; more; ) {
      // Vừa nhận xong thì không còn gì để đọc, và response thường sắp hiện ra thay.
      const tail = await call('response.tail', { id: receiving.id, from: now.next }).catch(
        () => null,
      );
      const shown = view.current;
      if (!tail || !shown) return;
      if (tail.turn !== now.turn) {
        shown.dispatch({ changes: { from: 0, to: shown.state.doc.length } });
        const isHalf = now.next > 0;
        Object.assign(now, { turn: tail.turn, next: 0 });
        if (isHalf) continue;
      }
      shown.dispatch({ changes: { from: shown.state.doc.length, insert: tail.text } });
      if (follows.current) toEnd(shown);
      now.next = tail.next;
      more = tail.more;
    }
  });

  return <div ref={box} className={styles.text} style={look} />;
}
