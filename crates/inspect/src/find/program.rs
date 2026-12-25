//! Biểu thức chính quy dưới dạng các bước nhỏ cho `Machine` chạy.

use super::{
    PatternError,
    fold::Fold,
    is_word,
    parse::{Item, Node, Parser, Set},
};

const LONGEST: usize = 20_000;

#[derive(Clone, Debug)]
pub(super) enum Op {
    Char(char),
    Any,
    Set(Set),
    Start,
    End,
    Edge(bool),
    /// Thử `first` trước, không được thì quay lại `second`.
    Split {
        first: usize,
        second: usize,
    },
    Jump(usize),
    /// Ghi vị trí hiện tại vào một ô nhớ.
    Save(usize),
    /// Bỏ cách này nếu từ lúc ghi ô nhớ tới giờ chưa đi thêm chữ nào, để vòng lặp không quay mãi.
    Moved(usize),
    Same(usize),
    /// Phần nhìn trước nằm ngay sau bước này và kết thúc bằng `Done`; khớp thì đi tiếp ở `next`.
    Ahead {
        wanted: bool,
        next: usize,
    },
    Done,
}

pub(super) struct Program {
    pub ops: Vec<Op>,
    pub slots: usize,
    pub names: Vec<Option<String>>,
    /// Ký tự mà mọi chỗ khớp đều bắt đầu bằng, để nhảy nhanh tới đó.
    pub first: Option<char>,
    /// So cả chữ hoa của ký tự vì chữ đang tìm đã được viết thường.
    fold: Fold,
}

pub(super) fn compile(text: &str, fold: Fold) -> Result<Program, PatternError> {
    let mut parser = Parser::new(text);
    let node = parser.parse()?;
    let groups = parser.names.len();
    let mut writer = Writer {
        ops: vec![],
        // Hai ô cho cả chỗ khớp, rồi hai ô cho mỗi nhóm.
        slots: (groups + 1) * 2,
        fold,
    };
    writer.write(&node)?;
    writer.push(Op::Done)?;
    let first = writer.ops.iter().find(|op| !matches!(op, Op::Save(_)));
    let first = match first {
        Some(Op::Char(c)) => Some(*c),
        _ => None,
    };
    Ok(Program {
        ops: writer.ops,
        slots: writer.slots,
        names: parser.names,
        first,
        fold,
    })
}

impl Program {
    pub fn holds(&self, set: &Set, c: char) -> bool {
        let has = |c: char| set.items.iter().any(|item| item.holds(c));
        let upper = || {
            !self.fold.case && c.is_lowercase() && {
                let mut upper = c.to_uppercase();
                upper.len() == 1 && upper.next().is_some_and(has)
            }
        };
        (has(c) || upper()) != set.negated
    }
}

impl Item {
    fn holds(self, c: char) -> bool {
        match self {
            Self::Range(low, high) => (low..=high).contains(&c),
            Self::Digit(wanted) => c.is_ascii_digit() == wanted,
            Self::Word(wanted) => is_word(c) == wanted,
            Self::Space(wanted) => c.is_whitespace() == wanted,
        }
    }
}

struct Writer {
    ops: Vec<Op>,
    slots: usize,
    fold: Fold,
}

impl Writer {
    fn push(&mut self, op: Op) -> Result<usize, PatternError> {
        if self.ops.len() == LONGEST {
            return Err(PatternError {
                message: "biểu thức này quá dài".into(),
                at: 0,
            });
        }
        self.ops.push(op);
        Ok(self.ops.len() - 1)
    }

    fn write(&mut self, node: &Node) -> Result<(), PatternError> {
        match node {
            Node::Char(c) => {
                let mut plain = vec![];
                self.fold.each(*c, |c| plain.push(c));
                for c in plain {
                    self.push(Op::Char(c))?;
                }
            }
            Node::Any => drop(self.push(Op::Any)?),
            Node::Set(set) => drop(self.push(Op::Set(self.folded(set)))?),
            Node::Start => drop(self.push(Op::Start)?),
            Node::End => drop(self.push(Op::End)?),
            Node::Edge(wanted) => drop(self.push(Op::Edge(*wanted))?),
            Node::Same(group) => drop(self.push(Op::Same(*group))?),
            Node::All(nodes) => {
                for node in nodes {
                    self.write(node)?;
                }
            }
            Node::Group(None, node) => self.write(node)?,
            Node::Group(Some(index), node) => {
                self.push(Op::Save(index * 2))?;
                self.write(node)?;
                self.push(Op::Save(index * 2 + 1))?;
            }
            Node::Either(ways) => self.either(ways)?,
            Node::Ahead { wanted, node } => {
                let ahead = self.push(Op::Done)?;
                self.write(node)?;
                self.push(Op::Done)?;
                self.ops[ahead] = Op::Ahead {
                    wanted: *wanted,
                    next: self.ops.len(),
                };
            }
            Node::Repeat {
                node,
                min,
                max,
                greedy,
            } => self.repeat(node, *min, *max, *greedy)?,
        }
        Ok(())
    }

    /// Ký tự đứng lẻ trong `[…]` cũng bỏ dấu, viết thường như chữ sẽ đem so.
    fn folded(&self, set: &Set) -> Set {
        let mut items = vec![];
        for item in &set.items {
            match *item {
                Item::Range(low, high) if low == high => {
                    self.fold.each(low, |c| items.push(Item::Range(c, c)));
                }
                item => items.push(item),
            }
        }
        Set {
            negated: set.negated,
            items,
        }
    }

    fn either(&mut self, ways: &[Node]) -> Result<(), PatternError> {
        let mut ends = vec![];
        for (index, way) in ways.iter().enumerate() {
            if index + 1 == ways.len() {
                self.write(way)?;
                break;
            }
            let split = self.push(Op::Done)?;
            self.write(way)?;
            ends.push(self.push(Op::Done)?);
            self.ops[split] = Op::Split {
                first: split + 1,
                second: self.ops.len(),
            };
        }
        for end in ends {
            self.ops[end] = Op::Jump(self.ops.len());
        }
        Ok(())
    }

    fn repeat(
        &mut self,
        node: &Node,
        min: u32,
        max: Option<u32>,
        greedy: bool,
    ) -> Result<(), PatternError> {
        for _ in 0..min {
            self.write(node)?;
        }
        let split = |body: usize, out: usize| match greedy {
            true => Op::Split {
                first: body,
                second: out,
            },
            false => Op::Split {
                first: out,
                second: body,
            },
        };
        let Some(max) = max else {
            let start = self.push(Op::Done)?;
            let slot = self.slots;
            self.slots += 1;
            self.push(Op::Save(slot))?;
            self.write(node)?;
            self.push(Op::Moved(slot))?;
            self.push(Op::Jump(start))?;
            self.ops[start] = split(start + 1, self.ops.len());
            return Ok(());
        };
        let mut starts = vec![];
        for _ in min..max {
            starts.push(self.push(Op::Done)?);
            self.write(node)?;
        }
        for start in starts {
            self.ops[start] = split(start + 1, self.ops.len());
        }
        Ok(())
    }
}
