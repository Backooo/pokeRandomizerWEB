/// Splits a Gen3 INI file into `(header, body)` pairs for its Ruby/Sapphire/Emerald/FireRed/LeafGreen sections.
pub fn split_section(raw: &str) -> Vec<(&str, &str)> {
    let mut sections = Vec::new();
    let mut current: Option<(&str, usize)> = None;
    const WANTED_PREFIXES: [&str; 5] = ["Ruby (", "Sapphire (", "Emerald (", "Fire Red (", "Leaf Green ("];

    for line in raw.lines() {
        let offset = line.as_ptr() as usize - raw.as_ptr() as usize;

        if let Some(header) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            if let Some((prev_header, start)) = current.take() {
                if WANTED_PREFIXES
                    .iter()
                    .any(|prefix| prev_header.starts_with(prefix))
                {
                    sections.push((prev_header, raw[start..offset].trim()));
                }
            }
            current = Some((header, offset + line.len()));
        }
    }
    if let Some((prev_header, start)) = current {
        if WANTED_PREFIXES
            .iter()
            .any(|prefix| prev_header.starts_with(prefix))
        {
            sections.push((prev_header, raw[start..].trim()));
        }
    }

    sections
}

/// Looks up `key` among a section's `Key=Value` lines and returns its value, if present.
pub fn parse_field<'a>(section: &'a str, key: &str) -> Option<&'a str> {
    for line in section.lines() {
        if let Some((k, value)) = line.split_once('=') {
            if key == k {
                return Some(value);
            }
        }
    }
    return None;
}

/// Parses a hex string (with or without a `0x` prefix) into a `u32`.
pub fn parse_hex_u32(value: &str) -> u32 {
    let rest = value.trim_start_matches("0x");
    u32::from_str_radix(rest, 16).unwrap()
}
