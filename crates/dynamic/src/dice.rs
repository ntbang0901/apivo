use rand::RngExt;
use rand::rngs::ThreadRng;

/// Source of randomness. Each thread has its own generator, so concurrent calls need no lock.
pub struct Dice(Source);

enum Source {
    Thread(ThreadRng),
    /// SplitMix64: the same seed gives the same sequence on every machine and every app version.
    Seeded(u64),
}

impl Default for Dice {
    fn default() -> Self {
        Self::new()
    }
}

impl Dice {
    pub fn new() -> Self {
        Self(Source::Thread(rand::rng()))
    }

    pub fn seeded(seed: u64) -> Self {
        Self(Source::Seeded(seed))
    }

    fn bits(&mut self) -> u64 {
        match &mut self.0 {
            Source::Thread(rng) => rng.random(),
            Source::Seeded(state) => {
                *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
                let mut mixed = *state;
                mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
                mixed ^ (mixed >> 31)
            }
        }
    }

    /// Both ends included.
    pub fn int(&mut self, low: u64, high: u64) -> u64 {
        if let Source::Thread(rng) = &mut self.0 {
            return rng.random_range(low..=high);
        }
        let span = u128::from(high - low) + 1;
        low + ((u128::from(self.bits()) * span) >> 64) as u64
    }

    pub fn coin(&mut self) -> bool {
        self.bits() & 1 == 1
    }

    /// One entry of a list in module `words`.
    pub fn choose(&mut self, list: &'static str) -> &'static str {
        let count = list.split('|').count() as u64;
        let at = self.int(0, count - 1) as usize;
        list.split('|').nth(at).unwrap_or_default()
    }

    pub fn pick(&mut self, list: &'static str) -> String {
        self.choose(list).to_owned()
    }

    pub fn chars(&mut self, alphabet: &str, count: u64) -> String {
        let alphabet: Vec<char> = alphabet.chars().collect();
        (0..count)
            .map(|_| alphabet[self.int(0, alphabet.len() as u64 - 1) as usize])
            .collect()
    }

    /// Replaces `0` with a digit, `2` with a digit from 2 to 9, `h` with a hex digit, `A` with an uppercase
    /// letter and `X` with an uppercase letter or digit. Other characters stay.
    pub fn fill(&mut self, pattern: &str) -> String {
        pattern
            .chars()
            .map(|c| match c {
                '0' => self.digit(0, 9),
                '2' => self.digit(2, 9),
                'h' => self.digit(0, 15),
                'A' => self.digit(10, 35).to_ascii_uppercase(),
                'X' => self.digit(0, 35).to_ascii_uppercase(),
                other => other,
            })
            .collect()
    }

    fn digit(&mut self, low: u64, high: u64) -> char {
        char::from_digit(self.int(low, high) as u32, 36).unwrap_or('0')
    }

    pub fn uuid(&mut self) -> String {
        let bits = u128::from(self.bits()) << 64 | u128::from(self.bits());
        // The four version bits (4) and two variant bits (10) have fixed positions in RFC 9562.
        let bits = bits & !(0xf << 76) & !(0b11 << 62) | (4 << 76) | (0b10 << 62);
        let hex = format!("{bits:032x}");
        let part = |from, to| &hex[from..to];
        [
            part(0, 8),
            part(8, 12),
            part(12, 16),
            part(16, 20),
            part(20, 32),
        ]
        .join("-")
    }
}
