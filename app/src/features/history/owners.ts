import { create } from 'zustand';
import { useSends } from '@/state/send';

/**
 * A result shown in a tab but sent by another request: a tab reopened from the history of a closed draft.
 * Keyed by result ID, so sending again in the tab ends it.
 */
const useOwners = create<Record<string, string>>(() => ({}));

export function setOwner(report: string, item: string): void {
  useOwners.setState({ [report]: item });
}

/** The request whose sends are the previous and next of the result shown in tab `id`. */
export function ownerOf(id: string): string {
  const report = useSends.getState().reports[id];
  return (report && useOwners.getState()[report.id]) ?? id;
}

export function useOwner(id: string): string {
  const report = useSends((state) => state.reports[id]?.id ?? '');
  return useOwners((owners) => owners[report]) ?? id;
}
