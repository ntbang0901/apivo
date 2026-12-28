import { PanelBottomOpen, PanelTopOpen } from 'lucide-react';
import { type ReactNode, useEffect, useRef } from 'react';
import { t } from '@/i18n';
import { showPane, usePane } from '@/shell/layout';
import { useShortcut } from '@/shell/shortcuts';
import { useDocs } from '@/state/docs';
import { Button } from '@/ui/Button';
import { SplitPane, useAcross } from '../SplitPane';
import styles from './Halves.module.css';

interface Props {
  id: string;
  sections: ReactNode;
  answer: ReactNode;
  busy: boolean;
}

/** Nửa soạn và nửa trả lời: xếp dọc, xếp ngang, hoặc chỉ một nửa. */
export function Halves({ id, sections, answer, busy }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const across = useAcross(box);
  const pane = usePane();
  const wasBusy = useRef(busy);
  useEffect(() => {
    // Gửi mà không thấy response thì tưởng là chưa gửi. Chỉ hiện lúc bắt đầu gửi: phóng to lại trong
    // lúc đợi là người dùng muốn thế.
    if (busy && !wasBusy.current && pane === 'request') showPane('both');
    wasBusy.current = busy;
  }, [busy, pane]);
  return (
    <div ref={box} className={styles.halves}>
      {pane === 'both' && <SplitPane across={across} request={sections} response={answer} />}
      {pane === 'request' && (
        <>
          {sections}
          <Strip id={id} pane="response" />
        </>
      )}
      {pane === 'response' && (
        <>
          <Strip id={id} pane="request" />
          {answer}
        </>
      )}
    </div>
  );
}

/** Chỗ của nửa đang bị cất, để người dùng biết nó còn đó và mở lại được. */
function Strip({ id, pane }: { id: string; pane: 'request' | 'response' }) {
  const isTop = pane === 'request';
  const keys = useShortcut(isTop ? 'view.maximizeResponse' : 'view.maximizeRequest');
  const isRequest = useDocs(({ docs }) => docs[id]?.doc.kind === 'request');
  const label = () => {
    if (isTop) return isRequest ? t('Show the request again') : t('Show the editor again');
    return isRequest ? t('Show the response again') : t('Show the replies again');
  };
  return (
    <div className={styles.strip} data-pane={pane}>
      <Button
        size="sm"
        variant="ghost"
        icon={isTop ? PanelTopOpen : PanelBottomOpen}
        shortcut={keys}
        onClick={() => showPane('both')}
      >
        {label()}
      </Button>
    </div>
  );
}
