//! Gen 3 text decoding, for the spoiler log. Source: pret/pokeemerald `charmap.txt`.

const END: u8 = 0xFF;

/// Western bytes 0x00–0x2E and 0x51–0x6F; unused positions are `None`.
fn western_special(byte: u8) -> Option<&'static str> {
    Some(match byte {
        0x00 => " ", 0x01 => "À", 0x02 => "Á", 0x03 => "Â", 0x04 => "Ç", 0x05 => "È", 0x06 => "É",
        0x07 => "Ê", 0x08 => "Ë", 0x09 => "Ì", 0x0B => "Î", 0x0C => "Ï", 0x0D => "Ò", 0x0E => "Ó",
        0x0F => "Ô", 0x10 => "Œ", 0x11 => "Ù", 0x12 => "Ú", 0x13 => "Û", 0x14 => "Ñ", 0x15 => "ß",
        0x16 => "à", 0x17 => "á", 0x19 => "ç", 0x1A => "è", 0x1B => "é", 0x1C => "ê", 0x1D => "ë",
        0x1E => "ì", 0x20 => "î", 0x21 => "ï", 0x22 => "ò", 0x23 => "ó", 0x24 => "ô", 0x25 => "œ",
        0x26 => "ù", 0x27 => "ú", 0x28 => "û", 0x29 => "ñ", 0x2A => "º", 0x2B => "ª", 0x2D => "&",
        0x2E => "+", 0x34 => "Lv", 0x35 => "=", 0x36 => ";", 0x51 => "¿", 0x52 => "¡", 0x53 => "PK",
        0x54 => "MN", 0x5A => "Í", 0x5B => "%", 0x5C => "(", 0x5D => ")", 0x68 => "â", 0x6F => "í",
        0x85 => "<", 0x86 => ">",
        _ => return None,
    })
}

const KANA: [&str; 0xA0] = [
    // 0x01–0x50 hiragana, 0x51–0xA0 katakana, same order
    "あ", "い", "う", "え", "お", "か", "き", "く", "け", "こ", "さ", "し", "す", "せ", "そ", "た",
    "ち", "つ", "て", "と", "な", "に", "ぬ", "ね", "の", "は", "ひ", "ふ", "へ", "ほ", "ま", "み",
    "む", "め", "も", "や", "ゆ", "よ", "ら", "り", "る", "れ", "ろ", "わ", "を", "ん", "ぁ", "ぃ",
    "ぅ", "ぇ", "ぉ", "ゃ", "ゅ", "ょ", "が", "ぎ", "ぐ", "げ", "ご", "ざ", "じ", "ず", "ぜ", "ぞ",
    "だ", "ぢ", "づ", "で", "ど", "ば", "び", "ぶ", "べ", "ぼ", "ぱ", "ぴ", "ぷ", "ぺ", "ぽ", "っ",
    "ア", "イ", "ウ", "エ", "オ", "カ", "キ", "ク", "ケ", "コ", "サ", "シ", "ス", "セ", "ソ", "タ",
    "チ", "ツ", "テ", "ト", "ナ", "ニ", "ヌ", "ネ", "ノ", "ハ", "ヒ", "フ", "ヘ", "ホ", "マ", "ミ",
    "ム", "メ", "モ", "ヤ", "ユ", "ヨ", "ラ", "リ", "ル", "レ", "ロ", "ワ", "ヲ", "ン", "ァ", "ィ",
    "ゥ", "ェ", "ォ", "ャ", "ュ", "ョ", "ガ", "ギ", "グ", "ゲ", "ゴ", "ザ", "ジ", "ズ", "ゼ", "ゾ",
    "ダ", "ヂ", "ヅ", "デ", "ド", "バ", "ビ", "ブ", "ベ", "ボ", "パ", "ピ", "プ", "ペ", "ポ", "ッ",
];

/// Bytes 0xA1–0xF6, shared by both character sets.
const COMMON: [&str; 0x56] = [
    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "!", "?", ".", "-", "·", "…", "“", "”", "‘",
    "’", "♂", "♀", "¥", ",", "×", "/", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L",
    "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z", "a", "b", "c", "d", "e",
    "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s", "t", "u", "v", "w", "x",
    "y", "z", "▶", ":", "Ä", "Ö", "Ü", "ä", "ö", "ü",
];

/// The Western byte for one character of a text the randomizer writes (`'` becomes the game's
/// apostrophe); `None` for characters the game has no byte for.
pub fn encode_char(c: char) -> Option<u8> {
    let c = if c == '\'' { '’' } else { c };
    let mut buf = [0; 4];
    let s: &str = c.encode_utf8(&mut buf);
    if let Some(i) = COMMON.iter().position(|&common| common == s) {
        return Some(0xA1 + i as u8);
    }
    (0..=u8::MAX).find(|&byte| western_special(byte) == Some(s))
}

/// Decodes text starting at `offset` up to its 0xFF terminator (or `max_len` bytes).
pub fn decode(rom: &[u8], offset: usize, max_len: usize, japanese: bool) -> String {
    let mut out = String::new();
    let end = (offset + max_len).min(rom.len());
    let mut i = offset;
    while i < end && rom[i] != END {
        let byte = rom[i];
        match byte {
            0xFC => i += 1, // control code with one argument, e.g. a colour
            0xFA | 0xFB | 0xFE => out.push(' '), // line breaks
            0xA1..=0xF6 => out.push_str(COMMON[(byte - 0xA1) as usize]),
            0x01..=0xA0 if japanese => out.push_str(KANA[(byte - 1) as usize]),
            0x00 if japanese => out.push('　'),
            _ => out.push_str(western_special(byte).unwrap_or("?")),
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_western_names_with_accents_and_digits() {
        // "ROUTE 101", "POKéMON", "Füße"
        assert_eq!(decode(&[0xCC, 0xC9, 0xCF, 0xCE, 0xBF, 0x00, 0xA2, 0xA1, 0xA2, 0xFF], 0, 20, false), "ROUTE 101");
        assert_eq!(decode(&[0xCA, 0xC9, 0xC5, 0x1B, 0xC7, 0xC9, 0xC8, 0xFF], 0, 20, false), "POKéMON");
        assert_eq!(decode(&[0xC0, 0xF6, 0x15, 0xD9, 0xFF], 0, 20, false), "Füße");
    }

    #[test]
    fn decodes_kana_in_japanese_roms() {
        // "フシギダネ" (Bulbasaur): フ 6C, シ 5C, ギ 88, ダ 91, ネ 68
        assert_eq!(decode(&[0x6C, 0x5C, 0x88, 0x91, 0x68, 0xFF], 0, 6, true), "フシギダネ");
    }

    #[test]
    fn stops_at_the_terminator_or_the_length_limit() {
        assert_eq!(decode(&[0xBB, 0xFF, 0xBC], 0, 3, false), "A");
        assert_eq!(decode(&[0xBB, 0xBC, 0xBD], 0, 2, false), "AB", "a name filling its field has no terminator");
    }
}
