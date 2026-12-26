import { EditorState } from '@codemirror/state';
import { EditorView } from '@codemirror/view';
import { useEffect, useLayoutEffect, useRef } from 'react';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import type { Receiving } from '@/state/send';
import { useSettings } from '@/state/settings';
import { useWrap } from '../body/BodyBar';
import { reading, viewerExtensions } from '../body/text/viewer';
import styles from './LiveResponse.module.css';

/** Cách đáy chừng này điểm ảnh vẫn tính là đang xem phần mới nhất. */
const NEAR_END = 24;

/** Chữ của phần đã nhận, tự cuộn theo tới khi người dùng cuộn lên đọc. */
export function LiveText({ receiving }: { receiving: Receiving }) {
  const box = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const read = useRef({ turn: 0, next: 0, busy: false, again: false });
  const [wrap] = useWrap();
  const lineNumbers = useSettings((settings) => settings.editor.lineNumbers);

  // biome-ignore lint/correctness/useExhaustiveDependencies: dựng một lần, chữ được nối thêm
  useLayoutEffect(() => {
    if (!box.current) return;
    const state = EditorState.create({
      extensions: viewerExtensions(t('Body đang nhận'), reading(wrap, lineNumbers)),
    });
    view.current = new EditorView({ state, parent: box.current });
    read.current = { turn: 0, next: 0, busy: false, again: false };
    return () => {
      view.current?.destroy();
      view.current = null;
    };
  }, []);

  // biome-ignore lint/correctness/useExhaustiveDependencies: có thêm byte hay sang lượt mới thì đọc tiếp
  useEffect(() => {
    const now = read.current;
    const append = async () => {
      // Đang đọc dở thì đọc thêm một lượt sau đó, không đọc chồng lên nhau.
      if (now.busy) {
        now.again = true;
        return;
      }
      now.busy = true;
      try {
        let more = true;
        while (more || now.again) {
          now.again = false;
          const tail = await call('response.tail', { id: receiving.id, from: now.next });
          const shown = view.current;
          if (!tail || !shown) return;
          if (tail.turn !== now.turn) {
            shown.dispatch({ changes: { from: 0, to: shown.state.doc.length } });
            const restart = now.next > 0;
            now.turn = tail.turn;
            now.next = 0;
            more = true;
            if (restart) continue;
          }
          const { scrollHeight, scrollTop, clientHeight } = shown.scrollDOM;
          const follows = scrollHeight - scrollTop - clientHeight < NEAR_END;
          const end = shown.state.doc.length;
          shown.dispatch({ changes: { from: end, insert: tail.text } });
          if (follows) {
            const last = shown.state.doc.length;
            shown.dispatch({ effects: EditorView.scrollIntoView(last, { y: 'end' }) });
          }
          now.next = tail.next;
          more = tail.more;
        }
      } finally {
        now.busy = false;
      }
    };
    // Vừa nhận xong thì response thường sắp hiện ra thay.
    void append().catch(() => {});
  }, [receiving.id, receiving.turn, receiving.bytes]);

  return <div ref={box} className={styles.text} />;
}
