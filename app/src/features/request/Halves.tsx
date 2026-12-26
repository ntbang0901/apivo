import { PanelBottomOpen, PanelTopOpen } from 'lucide-react';
import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react';
import { Group, Panel, type PanelImperativeHandle } from 'react-resizable-panels';
import { t } from '@/i18n';
import { showPane, usePane } from '@/shell/layout';
import { useShortcut } from '@/shell/shortcuts';
import { useWheelResize } from '@/shell/sizes';
import { recall, remember } from '@/state/memory';
import { useSends } from '@/state/send';
import { useSettings } from '@/state/settings';
import { Button } from '@/ui/Button';
import { Divider } from '@/ui/Divider';
import { ResponsePane } from '../response/ResponsePane';
import styles from './Halves.module.css';
import { RequestSections } from './RequestSections';

/** Rộng từ chừng này thì hai nửa đứng cạnh nhau mà vẫn đọc được. */
const WIDE = 900;
/** Kéo cửa sổ quanh mức đó thì bố cục không nhảy qua nhảy lại. */
const SLACK = 60;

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
      {pane === 'both' && <Both key={String(across)} id={id} across={across} />}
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

function useAcross(box: { current: HTMLElement | null }): boolean {
  const choice = useSettings((settings) => settings.requestLayout);
  const [isWide, setWide] = useState(false);
  useLayoutEffect(() => {
    const element = box.current;
    if (!element || choice !== 'auto') return;
    const check = () => {
      const width = element.offsetWidth;
      // Tab đang ẩn thì đo ra 0.
      if (width) setWide((was) => width >= (was ? WIDE - SLACK : WIDE));
    };
    check();
    const observer = new ResizeObserver(check);
    observer.observe(element);
    return () => observer.disconnect();
  }, [box, choice]);
  return choice === 'auto' ? isWide : choice === 'columns';
}

function Both({ id, across }: { id: string; across: boolean }) {
  // Nhiều tab cùng nằm trong trang, nên mỗi tab phải có ID riêng cho hai nửa của nó.
  const own = useId();
  const [first, second] = [`${own}request`, `${own}response`];
  const key = across ? 'size request share across' : 'size request share';
  const [share] = useState(() => recall(key, 50, 'app'));
  const request = useRef<PanelImperativeHandle>(null);
  const response = useRef<PanelImperativeHandle>(null);
  const top = useRef<HTMLDivElement>(null);
  const bottom = useRef<HTMLDivElement>(null);
  useWheelResize(top, request);
  useWheelResize(bottom, response);
  return (
    <Group
      orientation={across ? 'horizontal' : 'vertical'}
      defaultLayout={{ [first]: share, [second]: 100 - share }}
      onLayoutChanged={(layout, { requestedLayout }) =>
        // Cửa sổ thấp ép hai nửa lệch đi, nhưng cỡ người dùng muốn vẫn là cỡ cũ.
        remember(key, (requestedLayout ?? layout)[first], 'app')
      }
    >
      <Panel
        id={first}
        data-half="request"
        elementRef={top}
        panelRef={request}
        minSize={across ? 300 : 90}
      >
        <RequestSections id={id} />
      </Panel>
      <Divider
        label={t('Chia chỗ cho request và response')}
        onReset={() => request.current?.resize('50%')}
      />
      <Panel
        id={second}
        data-half="response"
        elementRef={bottom}
        panelRef={response}
        minSize={across ? 260 : 90}
      >
        <ResponsePane id={id} />
      </Panel>
    </Group>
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
