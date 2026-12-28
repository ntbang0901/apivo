//! Looks at the top-level boxes of an MP4 file to know whether it has enough to play.

/// Servers split a video into segments, and a response may be just one of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    /// Only the header part: frame size, codec. No picture or sound yet.
    Opening,
    /// Has picture or sound but lacks the header part, so no player can read it.
    Middle,
}

/// `None` when both parts are there, or when this is not MP4.
pub fn piece(bytes: &[u8]) -> Option<Piece> {
    let (mut opening, mut content) = (false, false);
    for name in boxes(bytes) {
        match &name {
            b"moov" => opening = true,
            b"mdat" => content = true,
            b"ftyp" | b"styp" | b"sidx" | b"ssix" | b"moof" | b"free" | b"skip" | b"emsg"
            | b"prft" | b"uuid" | b"meta" | b"wide" | b"mfra" => {}
            _ => return None,
        }
    }
    match (opening, content) {
        (true, false) => Some(Piece::Opening),
        (false, true) => Some(Piece::Middle),
        _ => None,
    }
}

/// The names of the top-level boxes. The last one may be cut off.
fn boxes(bytes: &[u8]) -> impl Iterator<Item = [u8; 4]> {
    let mut rest = bytes;
    std::iter::from_fn(move || {
        let size = u32::from_be_bytes(*rest.first_chunk()?);
        let name = *rest.get(4..)?.first_chunk()?;
        let size = match size {
            // Runs to the end of the file.
            0 => rest.len() as u64,
            // The real size is the 8 bytes after the name.
            1 => u64::from_be_bytes(*rest.get(8..)?.first_chunk()?),
            size => size.into(),
        };
        let size = usize::try_from(size.max(8)).unwrap_or(usize::MAX);
        rest = rest.get(size..).unwrap_or_default();
        Some(name)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(names: &[&str]) -> Vec<u8> {
        let one = |name: &&str| [&[0, 0, 0, 12], name.as_bytes(), b"abcd"].concat();
        names.iter().flat_map(one).collect()
    }

    #[test]
    fn a_piece_of_a_film_is_told_from_a_whole_one() {
        assert_eq!(
            piece(&file(&["ftyp", "moov", "sidx"])),
            Some(Piece::Opening)
        );
        assert_eq!(piece(&file(&["styp", "moof", "mdat"])), Some(Piece::Middle));
        assert_eq!(piece(&file(&["ftyp", "moov", "moof", "mdat"])), None);
        assert_eq!(piece(&file(&["ftyp", "mdat", "moov"])), None);
    }

    #[test]
    fn a_film_cut_short_still_has_something_to_play() {
        let mut cut = file(&["ftyp", "moov"]);
        cut.extend([0, 0, 1, 0]);
        cut.extend(b"mdat\x01\x02");
        assert_eq!(piece(&cut), None);
        let mut long = file(&["ftyp", "moov"]);
        long.extend([0, 0, 0, 1]);
        long.extend(b"mdat\xff\xff\xff\xff\xff\xff\xff\xff");
        assert_eq!(piece(&long), None);
    }

    #[test]
    fn other_things_are_left_alone() {
        for bytes in [&b""[..], b"ID3", b"\x1a\x45\xdf\xa3webm....", &[0; 64]] {
            assert_eq!(piece(bytes), None);
        }
    }
}
