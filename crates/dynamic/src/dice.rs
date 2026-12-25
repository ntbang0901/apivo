use rand::RngExt;
use rand::rngs::ThreadRng;

/// Nguồn ngẫu nhiên. Mỗi luồng có bộ sinh riêng, nên gọi cùng lúc từ nhiều luồng không cần khóa.
pub struct Dice(ThreadRng);

impl Dice {
    pub fn new() -> Self {
        Self(rand::rng())
    }

    /// Gồm cả hai đầu.
    pub fn int(&mut self, low: u64, high: u64) -> u64 {
        self.0.random_range(low..=high)
    }

    pub fn coin(&mut self) -> bool {
        self.0.random()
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
        let bits: u128 = self.0.random();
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
