/** Waiting no longer, so a stubborn server does not hold the user. */
const LIMIT = 500;

const works = new Set<() => Promise<unknown>>();

/**
 * What must finish when this window stops using the open workspace: switching, closing it, or closing the
 * window. The engine cannot know by itself, since another window may still have it open.
 */
export const beforeLeaving = (work: () => Promise<unknown>): void => {
  works.add(work);
};

export async function sayGoodbye(): Promise<void> {
  const all = Promise.allSettled([...works].map((work) => work()));
  await Promise.race([all, new Promise((done) => setTimeout(done, LIMIT))]);
}
