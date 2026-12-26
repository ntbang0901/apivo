import { useSends } from '@/state/send';
import { Page } from './Page';

export const useHasPage = (id: string): boolean =>
  useSends((state) => Boolean(state.reports[id]?.visualizer));

export function VisualizeSection({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]);
  return report?.visualizer ? <Page id={id} report={report} view={report.visualizer} /> : null;
}
