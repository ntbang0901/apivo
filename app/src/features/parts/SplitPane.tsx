import { type ReactNode, type RefObject, useId, useLayoutEffect, useRef, useState } from 'react';
import { Group, Panel, type PanelImperativeHandle } from 'react-resizable-panels';
import { t } from '@/i18n';
import { useWheelResize } from '@/shell/sizes';
import { recall, remember } from '@/state/memory';
import { useSettings } from '@/state/settings';
import { Divider } from '@/ui/Divider';

/** The smallest request half: section row, body type row, three editor lines and the error line. */
const LOWEST_REQUEST = 190;
const LOWEST = 90;
/** From this width the two halves stand side by side and stay readable. */
const WIDE = 900;
/** Dragging the window around this point does not make the layout jump back and forth. */
const SLACK = 60;

/** Height limit of the stacked halves, in pixels. */
const RESPONSE = { min: 120, max: 900, usual: 300 };
/**
 * Request head, address bar, section row, then 150 for content: body type, three editor lines, error line.
 */
const REQUEST_ROOM = 264;

/**
 * The tallest the response may be when stacked: leave room for the request half, but a short pane still gets
 * half, otherwise its content overflows.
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
  // Subtracts two more pixels: the library converts to percentages, and the divider takes one.
  return Math.min(RESPONSE.max, Math.max(height - REQUEST_ROOM - 2, Math.round(height / 2)));
}

/** Whether the halves stand side by side or stacked, by setting and container width. */
export function useAcross(box: RefObject<HTMLElement | null>): boolean {
  const choice = useSettings((settings) => settings.requestLayout);
  const [isWide, setWide] = useState(false);
  useLayoutEffect(() => {
    const element = box.current;
    if (!element || choice !== 'auto') return;
    const check = () => {
      const width = element.offsetWidth;
      // A hidden tab measures 0.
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

/** Request and response halves with a draggable divider. The ratio is remembered for all tabs. */
export function SplitPane(props: Props) {
  // The two arrangements have their own ratios, so changing arrangement rebuilds.
  return <Halves key={String(props.across)} {...props} />;
}

function Halves({ across, ...halves }: Props) {
  // Many tabs are in the page, so each needs its own IDs for its two halves.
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
      // Never dragged: stacked follows the natural size of the response, side by side splits in half.
      {...(share === null ? {} : { defaultLayout: { [first]: share, [second]: 100 - share } })}
      onLayoutChanged={(layout, { requestedLayout }) =>
        // A short window squeezes the halves, but the size the user wants stays.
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
 * In a short or zoomed window keeping both minimums would crush the other half, so then only enough to click
 * is kept.
 */
function useShort(half: RefObject<HTMLElement | null>, isStacked: boolean): boolean {
  const [isShort, setShort] = useState(false);
  useLayoutEffect(() => {
    const group = half.current?.parentElement;
    if (!group || !isStacked) return;
    const check = () => {
      // A hidden tab measures 0.
      if (group.offsetHeight) setShort(group.offsetHeight < 2 * LOWEST_REQUEST);
    };
    check();
    const observer = new ResizeObserver(check);
    observer.observe(group);
    return () => observer.disconnect();
  }, [half, isStacked]);
  return isShort;
}
