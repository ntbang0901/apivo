import { PanelBottomOpen, PanelTopOpen } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { t } from '@/i18n';
import { showPane, usePane } from '@/shell/layout';
import { useShortcut } from '@/shell/shortcuts';
import { useSends } from '@/state/send';
import { Button } from '@/ui/Button';
import { SplitPane, useAcross } from '../parts/SplitPane';
import { ResponsePane } from '../response/ResponsePane';
import styles from './Halves.module.css';
import { RequestSections } from './RequestSections';

/** Nửa soạn request và nửa response: xếp dọc, xếp ngang, hoặc chỉ một nửa. */
export function Halves({ id }: { id: string }) {
  const box = useRef<HTMLDivElement>(null);
  const across = useAcross(box);
  const pane = usePane();
  const isSending = useSends(({ sending }) => id in sending);
  const wasSending = useRef(isSending);
  useEffect(() => {
    // Gửi mà không thấy response thì tưởng là chưa gửi. Chỉ hiện lúc bắt đầu gửi: phóng to lại trong
    // lúc đợi là người dùng muốn thế.
    if (isSending && !wasSending.current && pane === 'request') showPane('both');
    wasSending.current = isSending;
  }, [isSending, pane]);
  return (
    <div ref={box} className={styles.halves}>
      {pane === 'both' && (
        <SplitPane
          across={across}
          request={<RequestSections id={id} />}
          response={<ResponsePane id={id} />}
        />
      )}
      {pane === 'request' && (
        <>
          <RequestSections id={id} />
          <Strip pane="response" />
        </>
      )}
      {pane === 'response' && (
        <>
          <Strip pane="request" />
          <ResponsePane id={id} />
        </>
      )}
    </div>
  );
}

/** Chỗ của nửa đang bị cất, để người dùng biết nó còn đó và mở lại được. */
function Strip({ pane }: { pane: 'request' | 'response' }) {
  const isRequest = pane === 'request';
  const keys = useShortcut(isRequest ? 'view.maximizeResponse' : 'view.maximizeRequest');
  return (
    <div className={styles.strip} data-pane={pane}>
      <Button
        size="sm"
        variant="ghost"
        icon={isRequest ? PanelTopOpen : PanelBottomOpen}
        shortcut={keys}
        onClick={() => showPane('both')}
      >
        {isRequest ? t('Hiện lại phần soạn request') : t('Hiện lại response')}
      </Button>
    </div>
  );
}
