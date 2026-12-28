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
/** Rộng từ chừng này thì hai nửa đứng cạnh nhau mà vẫn đọc được. */
const WIDE = 900;
/** Kéo cửa sổ quanh mức đó thì bố cục không nhảy qua nhảy lại. */
const SLACK = 60;

/** Giới hạn chiều cao khi hai nửa xếp chồng, tính bằng pixel. */
const RESPONSE = { min: 120, max: 900, usual: 300 };
/** Đầu request, ô địa chỉ, hàng mục, rồi 150 cho nội dung: kiểu body, ba dòng soạn, dòng báo lỗi. */
const REQUEST_ROOM = 264;

/**
 * Response cao nhất chừng nào khi xếp chồng: chừa chỗ cho nửa request, nhưng khung thấp thì vẫn được
 * một nửa, không thì nội dung của nó tràn ra.
 */
function useMostResponse(box: RefObject<HTMLElement | null>, across: boolean): number {
  const [height, setHeight] = useState(0);
  useLayoutEffect(() => {
    const element = box.current;
    if (!element || across) return;
    const observer = new ResizeObserver(() => {
      if (element.offsetHeight) setHeight(element.offsetHeight);
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, [box, across]);
  if (!height) return RESPONSE.max;
  // Trừ thêm hai pixel: thư viện đổi qua phần trăm, và vạch chia cũng ăn một pixel.
  return Math.min(RESPONSE.max, Math.max(height - REQUEST_ROOM - 2, Math.round(height / 2)));
}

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
  const [share] = useState(() => recall<number | null>(key, null, 'app'));
  const request = useRef<PanelImperativeHandle>(null);
  const response = useRef<PanelImperativeHandle>(null);
  const top = useRef<HTMLDivElement>(null);
  const bottom = useRef<HTMLDivElement>(null);
  useWheelResize(top, request);
  useWheelResize(bottom, response);
  const group = useRef<HTMLDivElement>(null);
  const mostResponse = useMostResponse(group, across);
  const nudge = (by: number) => {
    const now = response.current?.getSize().inPixels ?? 0;
    response.current?.resize(now - by);
  };
  const isShort = useShort(top, !across);
  return (
    <Group
      elementRef={group}
      orientation={across ? 'horizontal' : 'vertical'}
      // Chưa kéo bao giờ thì xếp chồng theo cỡ gốc của response, cạnh nhau thì chia đôi.
      {...(share === null ? {} : { defaultLayout: { [first]: share, [second]: 100 - share } })}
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
        label={t('Split between request and response')}
        onReset={() => response.current?.resize(across ? '50%' : RESPONSE.usual)}
        onNudge={nudge}
      />
      <Panel
        id={second}
        data-half="response"
        elementRef={bottom}
        panelRef={response}
        minSize={across ? 260 : isShort ? LOWEST : RESPONSE.min}
        {...(across ? {} : { maxSize: mostResponse })}
        {...(across || share !== null ? {} : { defaultSize: RESPONSE.usual })}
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
