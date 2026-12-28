//! A regular expression as small steps for `Machine` to run.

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
    /// Try `first`, and fall back to `second`.
    Split {
        first: usize,
        second: usize,
    },
    Jump(usize),
    /// Save the current position in a memory slot.
    Save(usize),
    /// Drop this path if nothing was consumed since the slot was saved, so loops do not spin forever.
    Moved(usize),
    Same(usize),
    /// The lookahead follows this step and ends with `Done`; on a match, continue at `next`.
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
    /// The character every match starts with, to jump to it quickly.
    pub first: Option<char>,
    /// The uppercase form is compared too because the searched text is already lowercased.
    fold: Fold,
}

pub(super) fn compile(text: &str, fold: Fold) -> Result<Program, PatternError> {
    let mut parser = Parser::new(text);
    let node = parser.parse()?;
    let groups = parser.names.len();
    let mut writer = Writer {
        ops: vec![],
        // Two slots for the whole match, then two per group.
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
                message: "this expression is too long".into(),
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

    /// A single character inside `[…]` loses its marks and is lowercased like the text it is compared with.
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
