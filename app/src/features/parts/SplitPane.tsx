import { type ReactNode, type RefObject, useId, useLayoutEffect, useRef, useState } from 'react';
import { Group, Panel, type PanelImperativeHandle } from 'react-resizable-panels';
import { t } from '@/i18n';
import { useWheelResize } from '@/shell/sizes';
import { recall, remember } from '@/state/memory';
import { useSettings } from '@/state/settings';
import { Divider } from '@/ui/Divider';

/** Nửa request thấp nhất: hàng mục, hàng kiểu body, ba dòng soạn và dòng báo lỗi. */
const LOWEST_REQUEST = 190;
const LOWEST = 90;
const LOWEST_RESPONSE = 120;
/** Rộng từ chừng này thì hai nửa đứng cạnh nhau mà vẫn đọc được. */
const WIDE = 900;
/** Kéo cửa sổ quanh mức đó thì bố cục không nhảy qua nhảy lại. */
const SLACK = 60;

/** Hai nửa nên đứng cạnh nhau hay xếp chồng, theo cài đặt và bề ngang của khung chứa. */
export function useAcross(box: RefObject<HTMLElement | null>): boolean {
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

interface Props {
  across: boolean;
  request: ReactNode;
  response: ReactNode;
}

/** Nửa request và nửa response, kéo được đường chia. Tỉ lệ nhớ chung cho mọi tab. */
export function SplitPane(props: Props) {
  // Hai cách xếp có tỉ lệ riêng, nên đổi cách xếp là dựng lại.
  return <Halves key={String(props.across)} {...props} />;
}

function Halves({ across, ...halves }: Props) {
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
  const isShort = useShort(top, !across);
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
        minSize={across ? 300 : isShort ? LOWEST : LOWEST_REQUEST}
      >
        {halves.request}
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
        minSize={across ? 260 : isShort ? LOWEST : LOWEST_RESPONSE}
      >
        {halves.response}
      </Panel>
    </Group>
  );
}

/**
 * Cửa sổ thấp hay phóng to thì giữ mức thấp nhất của cả hai nửa sẽ bóp nửa kia, nên khi đó chỉ giữ
 * mức tối thiểu để còn bấm được.
 */
function useShort(half: RefObject<HTMLElement | null>, isStacked: boolean): boolean {
  const [isShort, setShort] = useState(false);
  useLayoutEffect(() => {
    const group = half.current?.parentElement;
    if (!group || !isStacked) return;
    const check = () => {
      // Tab đang ẩn thì đo ra 0.
      if (group.offsetHeight) setShort(group.offsetHeight < 2 * LOWEST_REQUEST);
    };
    check();
    const observer = new ResizeObserver(check);
    observer.observe(group);
    return () => observer.disconnect();
  }, [half, isStacked]);
  return isShort;
}
