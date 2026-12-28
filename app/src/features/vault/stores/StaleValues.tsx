import { StaleNotice } from '@/features/parts/StaleNotice';
import { useSends } from '@/state/send';

export function StaleValues({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]);
  return report ? <StaleNotice id={id} report={report} /> : null;
}
