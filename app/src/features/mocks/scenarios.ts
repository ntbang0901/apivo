import type { MockDoc, MockScenario } from '@/engine/api';

/** Kịch bản mà mock đang dùng, hoặc sẽ dùng khi chạy. */
export const activeScenario = (doc: MockDoc, running?: string): MockScenario | undefined =>
  doc.scenarios.find((one) => one.name === running) ??
  doc.scenarios.find((one) => one.default) ??
  doc.scenarios[0];

/** Tên kịch bản đi được trong header: "Kho chậm" thành "kho-cham". */
export const scenarioName = (typed: string): string =>
  typed
    .normalize('NFD')
    .replace(/\p{M}/gu, '')
    .replace(/[đĐ]/g, 'd')
    .toLowerCase()
    .replace(/[^a-z0-9_]+/g, '-')
    .replace(/^-+|-+$/g, '');
