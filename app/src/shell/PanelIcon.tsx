import { PanelLeft, PanelRight } from 'lucide-react';

interface Props {
  side: 'left' | 'right';
  /** The panel's side of the icon is filled when open, to know at a glance without looking at the panel. */
  open: boolean;
}

export function PanelIcon({ side, open }: Props) {
  const Icon = side === 'left' ? PanelLeft : PanelRight;
  return (
    <Icon size={15} strokeWidth={1.2} absoluteStrokeWidth aria-hidden>
      {open && (
        <rect
          x={side === 'left' ? 4 : 15}
          y="4"
          width="5"
          height="16"
          fill="currentColor"
          stroke="none"
        />
      )}
    </Icon>
  );
}
