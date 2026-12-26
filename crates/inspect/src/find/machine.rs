use super::{
    Found, TooHard, is_edge,
    program::{Op, Program},
};

/// Số bước cho mỗi đoạn chữ, vì mẫu kiểu `(a+)+\1$` tăng gấp đôi sau mỗi ký tự và không bao giờ xong.
const BASE_STEPS: usize = 1_000_000;
const STEPS_PER_BYTE: usize = 20;
/// Quá số bước này mà chưa ra thì bắt đầu ghi nhớ những chỗ đã thử. Mẫu bình thường xong sớm hơn
/// nhiều nên không phải trả giá cho việc ghi nhớ.
const EASY_STEPS: usize = 10_000;
const EASY_PER_BYTE: usize = 8;
/// Bảng ghi nhớ lớn nhất, tính theo bit: 8 MB.
const MOST_NOTED: usize = 64_000_000;
/// Mỗi chỗ quay lại tốn 24 byte, nên giới hạn này là khoảng 50 MB.
const MOST_WAYS: usize = 2_000_000;

const NOWHERE: usize = usize::MAX;

enum Way {
    /// Thử tiếp từ bước này, ở vị trí này.
    Try(usize, usize),
    /// Trả ô nhớ về giá trị cũ khi quay lại.
    Restore(usize, usize),
}

pub(super) struct Machine<'a> {
    program: &'a Program,
    text: &'a str,
    slots: Vec<usize>,
    ways: Vec<Way>,
    steps: usize,
    tried: Option<Tried>,
}

/// Những cặp (bước, vị trí) đã đi qua mà không ra kết quả. Tới lại đó thì cũng không ra, nên mỗi cặp chỉ
/// phải thử một lần và mẫu nào cũng xong trong thời gian tỉ lệ với độ dài chữ.
struct Tried {
    bits: Vec<u64>,
    width: usize,
}

impl Tried {
    fn new(program: &Program, text: &str) -> Option<Self> {
        let width = text.len() + 1;
        let size = program.ops.len().checked_mul(width)?;
        // Kết quả của `\1` còn tùy nhóm 1 đã khớp chữ gì, nên không ghi nhớ được.
        let is_plain = !program.ops.iter().any(|op| matches!(op, Op::Same(_)));
        (is_plain && size <= MOST_NOTED).then(|| Self {
            bits: vec![0; size.div_ceil(64)],
            width,
        })
    }

    /// `false` nếu đã từng tới đây.
    fn note(&mut self, op: usize, at: usize) -> bool {
        let index = op * self.width + at;
        let bit = 1 << (index % 64);
        let is_new = self.bits[index / 64] & bit == 0;
        self.bits[index / 64] |= bit;
        is_new
    }
}

impl<'a> Machine<'a> {
    pub fn new(program: &'a Program, text: &'a str) -> Self {
        Self {
            program,
            text,
            slots: vec![NOWHERE; program.slots],
            ways: vec![],
            steps: BASE_STEPS + text.len().saturating_mul(STEPS_PER_BYTE),
            tried: None,
        }
    }

    /// Chỗ khớp đầu tiên bắt đầu từ `from` trở đi.
    pub fn next(&mut self, from: usize) -> Result<Option<Found>, TooHard> {
        let left = self.steps;
        let easy = EASY_STEPS + (self.text.len() - from.min(self.text.len())) * EASY_PER_BYTE;
        self.steps = easy.min(left);
        match self.search(from) {
            Ok(found) => {
                self.steps += left - easy.min(left);
                return Ok(found);
            }
            Err(TooHard) if left < easy => return Err(TooHard),
            Err(TooHard) => self.ways.clear(),
        }
        self.tried = Tried::new(self.program, self.text);
        self.steps = match &self.tried {
            // Mỗi cặp dẫn tới nhiều nhất hai cặp khác, nên thử hết cũng không quá chừng này bước.
            Some(tried) => tried.bits.len() * 64 * 3,
            None => left,
        };
        let found = self.search(from);
        if self.tried.take().is_some() {
            self.steps = left - easy;
        }
        found
    }

    fn search(&mut self, from: usize) -> Result<Option<Found>, TooHard> {
        let mut start = from;
        while start <= self.text.len() {
            if let Some(first) = self.program.first {
                match self.text[start..].find(first) {
                    Some(skip) => start += skip,
                    None => return Ok(None),
                }
            }
            self.slots.fill(NOWHERE);
            if let Some(end) = self.run(0, start)? {
                return Ok(Some(Found {
                    range: start..end,
                    groups: (1..=self.program.names.len())
                        .map(|group| self.group(group))
                        .collect(),
                }));
            }
            start = super::next_char(self.text, start);
        }
        Ok(None)
    }

    fn group(&self, group: usize) -> Option<std::ops::Range<usize>> {
        let (start, end) = (self.slots[group * 2], self.slots[group * 2 + 1]);
        (start != NOWHERE && end != NOWHERE).then_some(start..end)
    }

    /// Trả về chỗ kết thúc nếu khớp.
    fn run(&mut self, op: usize, at: usize) -> Result<Option<usize>, TooHard> {
        // Phần nhìn trước chạy lồng bên trong, nên chỉ được đụng tới những cách của chính nó.
        let floor = self.ways.len();
        let (mut op, mut at) = (op, at);
        loop {
            self.steps = self.steps.checked_sub(1).ok_or(TooHard)?;
            let is_new = self.tried.as_mut().is_none_or(|tried| tried.note(op, at));
            let step = match is_new {
                true => self.step(op, at)?,
                false => Step::Back,
            };
            match step {
                Step::To(next_op, next_at) => (op, at) = (next_op, next_at),
                Step::Done => {
                    self.ways.truncate(floor);
                    return Ok(Some(at));
                }
                Step::Back => match self.back(floor) {
                    Some(way) => (op, at) = way,
                    None => return Ok(None),
                },
            }
        }
    }

    fn back(&mut self, floor: usize) -> Option<(usize, usize)> {
        while self.ways.len() > floor {
            match self.ways.pop()? {
                Way::Try(op, at) => return Some((op, at)),
                Way::Restore(slot, old) => self.slots[slot] = old,
            }
        }
        None
    }

    fn remember(&mut self, way: Way) -> Result<(), TooHard> {
        if self.ways.len() == MOST_WAYS {
            return Err(TooHard);
        }
        self.ways.push(way);
        Ok(())
    }

    fn step(&mut self, op: usize, at: usize) -> Result<Step, TooHard> {
        let program = self.program;
        let next = || self.text[at..].chars().next();
        let take = |c: Option<char>, wanted: bool| match c {
            Some(c) if wanted => Step::To(op + 1, at + c.len_utf8()),
            _ => Step::Back,
        };
        let pass = |wanted: bool| match wanted {
            true => Step::To(op + 1, at),
            false => Step::Back,
        };
        Ok(match &program.ops[op] {
            Op::Char(wanted) => {
                let c = next();
                take(c, c == Some(*wanted))
            }
            Op::Any => {
                let c = next();
                take(c, !matches!(c, Some('\n' | '\r')))
            }
            Op::Set(set) => {
                let c = next();
                take(c, c.is_some_and(|c| program.holds(set, c)))
            }
            Op::Start => pass(at == 0 || self.text[..at].ends_with('\n')),
            Op::End => pass(at == self.text.len() || self.text[at..].starts_with(['\n', '\r'])),
            Op::Edge(wanted) => pass(self.is_word_edge(at) == *wanted),
            Op::Split { first, second } => {
                self.remember(Way::Try(*second, at))?;
                Step::To(*first, at)
            }
            Op::Jump(to) => Step::To(*to, at),
            Op::Save(slot) => {
                self.remember(Way::Restore(*slot, self.slots[*slot]))?;
                self.slots[*slot] = at;
                Step::To(op + 1, at)
            }
            Op::Moved(slot) => pass(self.slots[*slot] != at),
            Op::Same(group) => {
                let before = self.group(*group).map_or("", |range| &self.text[range]);
                match self.text[at..].starts_with(before) {
                    true => Step::To(op + 1, at + before.len()),
                    false => Step::Back,
                }
            }
            Op::Ahead { wanted, next } => {
                let floor = self.ways.len();
                let holds = self.run(op + 1, at)?.is_some();
                debug_assert_eq!(self.ways.len(), floor);
                match holds == *wanted {
                    true => Step::To(*next, at),
                    false => Step::Back,
                }
            }
            Op::Done => Step::Done,
        })
    }

    fn is_word_edge(&self, at: usize) -> bool {
        let near = |c: Option<char>| c.is_some_and(super::is_word);
        let before = near(self.text[..at].chars().next_back());
        let after = near(self.text[at..].chars().next());
        // Khác `is_edge`: ở đây một bên phải là chữ thuộc từ.
        is_edge(self.text, at) && (before || after)
    }
}

enum Step {
    To(usize, usize),
    Back,
    Done,
}
