/// Splits an INI file into `(header, body)` pairs for the sections whose header passes `keep`.
pub fn split_section(raw: &str, keep: impl Fn(&str) -> bool) -> Vec<(&str, &str)> {
    let mut sections = Vec::new();
    let mut current: Option<(&str, usize)> = None;

    for line in raw.lines() {
        let offset = line.as_ptr() as usize - raw.as_ptr() as usize;

        if let Some(header) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            if let Some((prev_header, start)) = current.take()
                && keep(prev_header)
            {
                sections.push((prev_header, raw[start..offset].trim()));
            }
            current = Some((header, offset + line.len()));
        }
    }
    if let Some((prev_header, start)) = current
        && keep(prev_header)
    {
        sections.push((prev_header, raw[start..].trim()));
    }

    sections
}

/// Resolves a section's `CopyFrom` chain, filling in any keys missing from `content`
/// with the (recursively resolved) values of the section it copies from. `CopyFrom` names a
/// section, or (in the Gen 5 ini) a section's `Game` code.
///
/// Lists (keys ending in `{}` or `[]`, one line per entry) come along only when the section
/// sets the flag `lists` names for them, as in UPR-FVX's `copyFrom`: a translation without
/// `CopyStaticPokemon=1` has its statics elsewhere, and the parent's offsets would hit other data.
pub fn resolve_copy_from(sections: &[(&str, &str)], content: &str, lists: &[(&str, &str)]) -> String {
    if let Some(parent_name) = parse_field(content, "CopyFrom") {
        let parent_content = sections
            .iter()
            .find(|(s, _)| *s == parent_name)
            .or_else(|| sections.iter().find(|(_, c)| parse_field(c, "Game") == Some(parent_name)))
            .map(|(_, s)| s)
            .expect("CopyFrom points to a section, that does not exist");
        let resolved_parent = resolve_copy_from(sections, parent_content, lists);
        let flag_set = |flag: &str| parse_field(content, flag) == Some("1");
        let copies = |key: &str| match lists.iter().find(|(list, _)| *list == key) {
            _ if key == "StaticPokemonGameCorner{}" && flag_set("IgnoreGameCornerStatics") => false,
            Some((_, flag)) => flag_set(flag),
            None => !key.ends_with("{}") && !key.ends_with("[]"),
        };
        let mut result = content.to_string();
        for line in resolved_parent.lines() {
            if let Some((key, _)) = line.split_once('=')
                && parse_field(content, key).is_none()
                && copies(key)
            {
                result.push('\n');
                result.push_str(line);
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
            Some((file.trim().parse().ok()?, parse_number(offset.trim())? as usize))
        })
        .collect()
}

/// Hex with a `0x` prefix, decimal without (the DS inis mix both, e.g. `782:639, 782:0x361`).
pub fn parse_number(value: &str) -> Option<u32> {
    match value.strip_prefix("0x").or_else(|| value.strip_prefix("0X")) {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => value.parse().ok(),
    }
}

/// Looks up `key` among a section's `Key=Value` lines and returns its value, if present.
pub fn parse_field<'a>(section: &'a str, key: &str) -> Option<&'a str> {
    for line in section.lines() {
        if let Some((k, value)) = line.split_once('=')
            && key == k
        {
            return Some(value);
        }
    }
    None
}

/// Parses a hex string (with or without a `0x` prefix) into a `u32`.
pub fn parse_hex_u32(value: &str) -> u32 {
    let rest = value.trim_start_matches("0x");
    u32::from_str_radix(rest, 16).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_offsets_read_hex_only_with_a_prefix() {
        let line = "StarterOffsets1=[782:639, 782:0x361]";
        assert_eq!(parse_file_offsets(line, "StarterOffsets1"), vec![(782, 639), (782, 0x361)]);
        assert_eq!(parse_file_offsets("X={Species=[342:0x261, 342:0x2BE]}", "Species"), vec![(342, 0x261), (342, 0x2BE)]);
    }

    #[test]
    fn lists_are_copied_only_with_their_flag() {
        let parent = "A=1\nStaticPokemon{}={Species=[0x10]}\nRoamingPokemon{}={Species=[0x20]}\nTMText[]=[1]";
        let sections = [("P", parent)];
        let lists = [("StaticPokemon{}", "CopyStaticPokemon"), ("RoamingPokemon{}", "CopyRoamingPokemon")];
        let plain = resolve_copy_from(&sections, "CopyFrom=P", &lists);
        assert!(plain.contains("A=1") && !plain.contains("{}") && !plain.contains("[]"), "{plain}");
        let statics = resolve_copy_from(&sections, "CopyStaticPokemon=1\nCopyFrom=P", &lists);
        assert!(statics.contains("StaticPokemon{}") && !statics.contains("RoamingPokemon{}"), "{statics}");
    }
}
