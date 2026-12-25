//! Danh sách từ. Mỗi danh sách là một chuỗi, các mục ngăn nhau bằng `|`.

mod business;
mod files;
mod lorem;
mod money;
mod people;
mod places;
mod tech;

pub use business::*;
pub use files::*;
pub use lorem::*;
pub use money::*;
pub use people::*;
pub use places::*;
pub use tech::*;

/// Nguồn cho `$randomWord` và tên file.
pub const EVERYDAY: &[&str] = &[
    ABBREVIATIONS,
    ADJECTIVES,
    BS_ADJECTIVES,
    BS_NOUNS,
    BS_VERBS,
    CATCH_DESCRIPTORS,
    COLORS,
    COUNTRIES,
    DEPARTMENTS,
    ING_VERBS,
    JOB_AREAS,
    NOUNS,
    PRODUCTS,
    PRODUCT_MATERIALS,
    STREET_SUFFIXES,
];
