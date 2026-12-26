use rand::RngExt;
use rand::rngs::ThreadRng;

/// Nguồn ngẫu nhiên. Mỗi luồng có bộ sinh riêng, nên gọi cùng lúc từ nhiều luồng không cần khóa.
pub struct Dice(Source);

enum Source {
    Thread(ThreadRng),
    /// SplitMix64: cùng hạt giống thì ra cùng dãy số, trên mọi máy và mọi bản app.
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

    /// Gồm cả hai đầu.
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

    /// Một mục trong danh sách của module `words`.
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

    /// Thay `0` bằng chữ số, `2` bằng chữ số từ 2 đến 9, `h` bằng chữ số hệ 16, `A` bằng chữ
    /// cái hoa, `X` bằng chữ cái hoa hoặc chữ số. Ký tự khác giữ nguyên.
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
        // Bốn bit phiên bản (4) và hai bit biến thể (10) có vị trí cố định trong RFC 9562.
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
