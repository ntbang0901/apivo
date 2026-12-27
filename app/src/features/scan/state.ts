import { create } from 'zustand';
import type { ScanFinding, ScanSettings } from '@/engine/api';

interface Scan {
  /** `null` khi chưa đọc được mức xử lý của workspace. */
  settings: ScanSettings | null;
  /** Những chỗ nghi ngờ của từng phần tử đang mở. */
  found: Record<string, ScanFinding[]>;
  /** Vì sao danh sách bỏ qua của workspace không đọc được. */
  problem: string | null;
  /** Những chỗ người dùng bấm "Để sau", tới khi tắt app. */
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

/** Đưa lại những chỗ đã để sau, khi người dùng đang đứng chờ lưu chúng. */
export function bringBack(findings: ScanFinding[]): void {
  const keys = new Set(findings.map(laterKey));
  useScan.setState(({ later }) => ({ later: new Set([...later].filter((key) => !keys.has(key))) }));
}
