/// Splits an INI file into `(header, body)` pairs for the sections whose header passes `keep`.
pub fn split_section(raw: &str, keep: impl Fn(&str) -> bool) -> Vec<(&str, &str)> {
    let mut sections = Vec::new();
    let mut current: Option<(&str, usize)> = None;

    for line in raw.lines() {
        let offset = line.as_ptr() as usize - raw.as_ptr() as usize;

        if let Some(header) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            if let Some((prev_header, start)) = current.take() {
                if keep(prev_header) {
                    sections.push((prev_header, raw[start..offset].trim()));
                }
            }
            current = Some((header, offset + line.len()));
        }
    }
    if let Some((prev_header, start)) = current {
        if keep(prev_header) {
            sections.push((prev_header, raw[start..].trim()));
        }
    }

    sections
}

/// Resolves a section's `CopyFrom` chain, filling in any keys missing from `content`
/// with the (recursively resolved) values of the section it copies from.
pub fn resolve_copy_from(sections: &[(&str, &str)], content: &str) -> String {
    if let Some(parent_name) = parse_field(content, "CopyFrom") {
        let parent_content = sections
            .iter()
            .find(|(s, _)| *s == parent_name)
            .map(|(_, s)| s)
            .expect("CopyFrom points to a section, that does not exist");
        let resolved_parent = resolve_copy_from(sections, parent_content);
        let mut result = content.to_string();
        for line in resolved_parent.lines() {
            if let Some((key, _)) = line.split_once('=') {
                if parse_field(content, key).is_none() {
                    result.push('\n');
                    result.push_str(line);
                }
            }
        }
        result
    } else {
        content.to_string()
    }
}

/// Parses `342:0x261`-style `file:offset` pairs out of `Key=[a:b, c:d]` inside an entry.
pub fn parse_file_offsets(entry: &str, key: &str) -> Vec<(u16, usize)> {
    let Some(list) = entry.split_once(&format!("{key}=[")).and_then(|(_, rest)| rest.split_once(']')).map(|(l, _)| l) else {
        return Vec::new();
    };
    list.split(',')
        .filter_map(|pair| {
            let (file, offset) = pair.trim().split_once(':')?;
            Some((file.trim().parse().ok()?, parse_hex_u32(offset.trim()) as usize))
        })
        .collect()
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
