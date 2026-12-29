import { create } from 'zustand';
import type { ScanFinding, ScanSettings } from '@/engine/api';

interface Scan {
  /** `null` while the workspace's handling level is unread. */
  settings: ScanSettings | null;
  /** Suspicious places of each open item. */
  found: Record<string, ScanFinding[]>;
  /** Why the workspace's ignore list cannot be read. */
  problem: string | null;
  /** Places the user chose "Later" for, until the app closes. */
  later: Set<string>;
}

export const useScan = create<Scan>(() => ({
  settings: null,
  found: {},
  problem: null,
  later: new Set(),
}));

export const laterKey = ({ item, pointer, rule, masked }: ScanFinding): string =>
  [item, pointer, rule, masked].join('|');

export function setFound(id: string, findings: ScanFinding[]): void {
  useScan.setState(({ found: { [id]: _, ...found } }) => ({
    found: findings.length ? { ...found, [id]: findings } : found,
  }));
}

export function putOff(findings: ScanFinding[]): void {
  useScan.setState(({ later }) => ({ later: new Set([...later, ...findings.map(laterKey)]) }));
}

/** Brings back places set aside, when the user is waiting to save them. */
export function bringBack(findings: ScanFinding[]): void {
  const keys = new Set(findings.map(laterKey));
  useScan.setState(({ later }) => ({ later: new Set([...later].filter((key) => !keys.has(key))) }));
}
