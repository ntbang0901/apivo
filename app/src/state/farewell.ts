/** Đợi lâu hơn thì thôi, để một server lì không giữ người dùng lại. */
const LIMIT = 500;

const works = new Set<() => Promise<unknown>>();

/**
 * Việc phải xong khi cửa sổ này thôi dùng workspace đang mở: sang workspace khác, đóng nó, hay đóng cửa
 * sổ. Phần ruột không tự biết, vì cửa sổ khác có thể vẫn đang mở cùng workspace.
 */
export const beforeLeaving = (work: () => Promise<unknown>): void => {
  works.add(work);
};

export async function sayGoodbye(): Promise<void> {
  const all = Promise.allSettled([...works].map((work) => work()));
  await Promise.race([all, new Promise((done) => setTimeout(done, LIMIT))]);
}
