//! Mẫu header cũng tìm được, dù chúng không phải phần tử của cây. Thay hàng loạt không sửa chúng.

use s1post_inspect::find::Finder;
use s1post_shared::search::places::Searchable;
use s1post_store::HeaderPreset;
use serde::Serialize;
use ts_rs::TS;

use super::{
    SearchFilter,
    hit::{Ruler, SearchHit},
};

#[derive(Serialize, TS)]
pub(super) struct PresetHit {
    preset: HeaderPreset,
    hits: Vec<SearchHit>,
}

pub(super) fn find(
    presets: Vec<HeaderPreset>,
    filter: &SearchFilter,
    finder: &Finder,
) -> Vec<PresetHit> {
    // Mẫu không có method, tag, và không nằm trong collection nào.
    if !filter.methods.is_empty() || !filter.tags.is_empty() || filter.within.is_some() {
        return vec![];
    }
    presets
        .into_iter()
        .filter_map(|preset| {
            let mut hits = vec![];
            preset.visit(&mut |piece| {
                if !filter.places.is_empty() && !filter.places.contains(&piece.place) {
                    return;
                }
                let mut ruler = Ruler::default();
                for found in finder.find(&piece.text).unwrap_or_default() {
                    hits.push(SearchHit::new(&piece, &found, &mut ruler, finder, None));
                }
            });
            (!hits.is_empty()).then_some(PresetHit { preset, hits })
        })
        .collect()
}
