//! So một chữ với mẫu, thử lần lượt mọi cách.

use super::{Re, is_word};

/// Quá số bước này thì mẫu thuộc loại chạy mãi không xong, coi như khớp.
pub(super) const MOST_STEPS: usize = 200_000;
/// Mỗi bước đi sâu thêm một tầng gọi hàm, nên phải dừng trước khi tràn ngăn xếp.
const DEEPEST_RUN: usize = 800;

pub(super) struct Run<'t> {
    pub chars: &'t [char],
    pub steps: usize,
    pub depth: usize,
    pub ignores_case: bool,
}

type Next<'n> = &'n mut dyn FnMut(&mut Run, usize) -> bool;

impl Run<'_> {
    pub fn go(&mut self, re: &Re, at: usize, next: Next) -> bool {
        self.steps += 1;
        if self.depth > DEEPEST_RUN {
            self.steps = MOST_STEPS + 1;
        }
        if self.steps > MOST_STEPS {
            return false;
        }
        self.depth += 1;
        let found = self.step(re, at, next);
        self.depth -= 1;
        found
    }

    fn step(&mut self, re: &Re, at: usize, next: Next) -> bool {
        match re {
            Re::One(set) => {
                let Some(c) = self.chars.get(at).copied() else {
                    return false;
                };
                let other = |c: char| {
                    let mut lower = c.to_lowercase();
                    let lower = lower.next().unwrap_or(c);
                    let upper = c.to_uppercase().next().unwrap_or(c);
                    set.has(lower) || set.has(upper)
                };
                (set.has(c) || self.ignores_case && other(c)) && next(self, at + 1)
            }
            Re::All(items) => self.sequence(items, at, next),
            Re::Any(branches) => branches.iter().any(|branch| self.go(branch, at, next)),
            Re::Repeat(inside, least, most) => self.repeat(inside, *least, *most, at, next),
            Re::Start => at == 0 && next(self, at),
            Re::End => at == self.chars.len() && next(self, at),
            Re::Edge(wanted) => {
                let is_word = |at: Option<usize>| {
                    let c = at.and_then(|at| self.chars.get(at));
                    c.is_some_and(|c| is_word(*c))
                };
                let edge = is_word(at.checked_sub(1)) != is_word(Some(at));
                edge == *wanted && next(self, at)
            }
            Re::Look {
                inside,
                ahead,
                wanted,
            } => {
                let found = if *ahead {
                    self.go(inside, at, &mut |_, _| true)
                } else {
                    (0..=at).any(|start| self.go(inside, start, &mut |_, end| end == at))
                };
                found == *wanted && next(self, at)
            }
        }
    }

    fn sequence(&mut self, items: &[Re], at: usize, next: Next) -> bool {
        match items.split_first() {
            None => next(self, at),
            Some((first, rest)) => self.go(first, at, &mut |run, at| run.sequence(rest, at, next)),
        }
    }

    fn repeat(&mut self, inside: &Re, least: usize, most: usize, at: usize, next: Next) -> bool {
        // Lặp một ký tự thì đi bằng vòng lặp, để chữ dài không làm tràn ngăn xếp.
        if matches!(inside, Re::One(_)) {
            let mut end = at;
            while end - at < most && self.go(inside, end, &mut |_, _| true) {
                end += 1;
            }
            while end >= at + least {
                if next(self, end) {
                    return true;
                }
                if end == at {
                    break;
                }
                end -= 1;
            }
            return false;
        }
        let more = most > 0
            && self.go(inside, at, &mut |run, end| {
                (end > at || least > 0)
                    && run.repeat(inside, least.saturating_sub(1), most - 1, end, next)
            });
        more || least == 0 && next(self, at)
    }
}
