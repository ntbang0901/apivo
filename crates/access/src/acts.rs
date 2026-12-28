use crate::Act::*;

macro_rules! acts {
    ($($name:ident = $bit:literal),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Act { $($name = $bit),* }

        impl Act {
            pub const ALL_ACTS: &[Act] = &[$(Act::$name),*];
        }

        /// Act names, used as the type parameter of `Pass`.
        pub mod need {
            $(pub struct $name;
            impl super::Need for $name {
                const ACT: super::Act = super::Act::$name;
            })*
        }
    };
}

pub trait Need: Send + 'static {
    const ACT: Act;
}

acts! {
    See = 0, Read = 1, Run = 2, Comment = 3, Fork = 4, Export = 5,
    Edit = 6, Create = 7, Remove = 8, Deploy = 9, Share = 10, Publish = 11,
    Settings = 12, Members = 13,
    UseSecret = 14, RevealSecret = 15, ManageSecret = 16,
    TeamMembers = 17, TeamSettings = 18, Keys = 19, Audit = 20, Billing = 21, Groups = 22,
    CreateWorkspace = 23, ApprovePublic = 24, Catalog = 25, Governance = 26, ServerSettings = 27,
    Backup = 28,
}

/// A set of acts.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Acts(pub u64);

impl Acts {
    pub(crate) const NONE: Self = Self(0);
    pub(crate) const ALL: Self = Self(u64::MAX);

    pub(crate) const fn of(list: &[Act]) -> Self {
        let mut bits = 0;
        let mut i = 0;
        while i < list.len() {
            bits |= 1 << list[i] as u64;
            i += 1;
        }
        Self(bits)
    }

    pub fn has(self, act: Act) -> bool {
        self.0 & (1 << act as u64) != 0
    }

    pub(crate) fn or(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub(crate) fn and(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    pub(crate) fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}

pub(crate) const READ: Acts = Acts::of(&[See, Read, Run, Comment, Fork, Export]);
pub(crate) const WRITE: Acts = Acts::of(&[
    See, Read, Run, Comment, Fork, Export, Edit, Create, Remove, Deploy, Share, Publish,
]);
pub(crate) const LEAD: Acts = Acts::of(&[
    See, Read, Run, Comment, Fork, Export, Edit, Create, Remove, Deploy, Share, Publish, Settings,
    Members,
]);
pub(crate) const PUBLIC: Acts = Acts::of(&[See, Read, Fork]);
/// All that a read-only key or a frozen team can still do.
pub(crate) const HARMLESS: Acts = Acts::of(&[See, Read, Export, Audit]);
pub(crate) const SECRET: Acts = Acts::of(&[UseSecret, RevealSecret, ManageSecret]);
