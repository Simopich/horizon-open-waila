//! Formatting helpers for numbers, registry identifiers, colors, and block properties.

/// Format a large unsigned integer concisely (e.g. `850`, `12.5k`, `2.4M`, `1.2G`).
pub fn format_compact(value: u64) -> String {
    if value < 1_000 {
        value.to_string()
    } else if value < 1_000_000 {
        format_scaled(value, 1_000, 'k')
    } else if value < 1_000_000_000 {
        format_scaled(value, 1_000_000, 'M')
    } else {
        format_scaled(value, 1_000_000_000, 'G')
    }
}

fn format_scaled(value: u64, unit: u64, suffix: char) -> String {
    let whole = value / unit;
    let tenths = ((value % unit) * 10) / unit;
    if tenths == 0 || whole >= 100 {
        format!("{whole}{suffix}")
    } else {
        format!("{whole}.{tenths}{suffix}")
    }
}

/// Format an energy reading such as `"12.5k / 100k FE"`.
pub fn format_energy(stored: u64, capacity: u64) -> String {
    format!(
        "{} / {} FE",
        format_compact(stored),
        format_compact(capacity)
    )
}

/// Format a fluid reading such as `"4.0k / 8.0k mB"`.
pub fn format_fluid_amount(amount: u64, capacity: u64) -> String {
    if capacity > 0 {
        format!(
            "{} / {} mB",
            format_compact(amount),
            format_compact(capacity)
        )
    } else {
        format!("{} mB", format_compact(amount))
    }
}

/// Split a namespaced identifier `"modid:some_block"` into `("modid", "some_block")`.
pub fn split_id(id: &str) -> (&str, &str) {
    match id.split_once(':') {
        Some((ns, path)) => (ns, path),
        None => ("minecraft", id),
    }
}

/// Convert a registry path like `"oak_planks"` or `"xp_tank"` into `"Oak Planks"` / `"XP Tank"`.
pub fn humanize_id(id: &str) -> String {
    let (_, path) = split_id(id);
    let leaf = path.rsplit('/').next().unwrap_or(path);
    let mut out = String::with_capacity(leaf.len());
    for (idx, word) in leaf.split('_').filter(|w| !w.is_empty()).enumerate() {
        if idx > 0 {
            out.push(' ');
        }
        match word {
            "xp" => out.push_str("XP"),
            "fe" => out.push_str("FE"),
            "mb" => out.push_str("mB"),
            "tnt" => out.push_str("TNT"),
            "id" => out.push_str("ID"),
            _ => {
                let mut chars = word.chars();
                if let Some(first) = chars.next() {
                    for c in first.to_uppercase() {
                        out.push(c);
                    }
                    out.push_str(chars.as_str());
                }
            }
        }
    }
    if out.is_empty() {
        id.to_owned()
    } else {
        out
    }
}

/// Parse `#RRGGBB` or `#AARRGGBB` into straight-alpha ARGB `u32`.
pub fn parse_hex_color(input: &str) -> Option<u32> {
    let hex = input.trim().strip_prefix('#').unwrap_or(input.trim());
    match hex.len() {
        6 => u32::from_str_radix(hex, 16).ok().map(|rgb| 0xFF00_0000 | rgb),
        8 => u32::from_str_radix(hex, 16).ok(),
        _ => None,
    }
}

/// Convert a Minecraft note block pitch `0..=24` into its musical note name (`F#3` .. `F#5`).
pub fn note_name(note: u32) -> &'static str {
    const NOTES: [&str; 25] = [
        "F#3", "G3", "G#3", "A3", "A#3", "B3", "C4", "C#4", "D4", "D#4", "E4", "F4", "F#4", "G4",
        "G#4", "A4", "A#4", "B4", "C5", "C#5", "D5", "D#5", "E5", "F5", "F#5",
    ];
    NOTES[(note as usize).min(24)]
}

/// Convert a direction name to a clean capitalized label.
pub fn face_label(face: &str) -> &'static str {
    match face.to_ascii_lowercase().as_str() {
        "north" => "North",
        "south" => "South",
        "east" => "East",
        "west" => "West",
        "up" => "Up",
        "down" => "Down",
        _ => "Unknown",
    }
}

/// Truncate a string cleanly to at most `max_chars` Unicode characters.
pub fn truncate_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_owned();
    }
    if max_chars <= 1 {
        return text.chars().take(max_chars).collect();
    }
    let mut out: String = text.chars().take(max_chars - 1).collect();
    out.push('…');
    out
}

/// Guess the required tool label and minimum tier from vanilla block IDs.
/// Returns `Some((tool_name, min_tier))` where `min_tier` is `""`, `"Wood"`, `"Stone"`,
/// `"Iron"`, or `"Diamond"`.
pub fn guess_harvest_info(block_id: &str) -> Option<(&'static str, &'static str)> {
    let (ns, path) = split_id(block_id);
    if ns != "minecraft" {
        return None;
    }
    if matches!(
        path,
        "obsidian" | "crying_obsidian" | "ancient_debris" | "netherite_block" | "respawn_anchor"
    ) {
        return Some(("Pickaxe", "Diamond"));
    }
    if matches!(
        path,
        "diamond_ore"
            | "deepslate_diamond_ore"
            | "diamond_block"
            | "emerald_ore"
            | "deepslate_emerald_ore"
            | "emerald_block"
            | "gold_ore"
            | "deepslate_gold_ore"
            | "gold_block"
            | "raw_gold_block"
            | "redstone_ore"
            | "deepslate_redstone_ore"
            | "redstone_block"
    ) {
        return Some(("Pickaxe", "Iron"));
    }
    if matches!(
        path,
        "iron_ore"
            | "deepslate_iron_ore"
            | "iron_block"
            | "raw_iron_block"
            | "copper_ore"
            | "deepslate_copper_ore"
            | "copper_block"
            | "raw_copper_block"
            | "lapis_ore"
            | "deepslate_lapis_ore"
            | "lapis_block"
    ) {
        return Some(("Pickaxe", "Stone"));
    }
    if path.contains("stone")
        || path.contains("cobble")
        || path.contains("brick")
        || path.contains("deepslate")
        || path.contains("basalt")
        || path.contains("andesite")
        || path.contains("granite")
        || path.contains("diorite")
        || path.contains("concrete")
        || path.contains("terracotta")
        || path.contains("quartz")
        || path.contains("prismarine")
        || path.contains("netherrack")
        || path.contains("end_stone")
        || path.contains("furnace")
        || path.contains("smoker")
        || path.contains("hopper")
        || path.contains("dispenser")
        || path.contains("dropper")
        || path.contains("observer")
        || path.contains("piston")
        || path.contains("anvil")
        || path.contains("cauldron")
        || path.contains("iron_door")
        || path.contains("iron_trapdoor")
        || path.contains("spawner")
        || path.contains("enchanting_table")
        || path.contains("ender_chest")
        || path.contains("shulker_box")
        || path.contains("brewing_stand")
        || path.contains("lantern")
        || path.contains("chain")
        || path.contains("rail")
    {
        return Some(("Pickaxe", "Wood"));
    }
    if path.contains("planks")
        || path.contains("log")
        || path.contains("wood")
        || path.contains("chest")
        || path.contains("barrel")
        || path.contains("crafting_table")
        || path.contains("bookshelf")
        || path.contains("lectern")
        || path.contains("fence")
        || path.contains("door")
        || path.contains("trapdoor")
        || path.contains("sign")
        || path.contains("composter")
        || path.contains("bee_nest")
        || path.contains("beehive")
        || path.contains("note_block")
        || path.contains("jukebox")
        || path.contains("melon")
        || path.contains("pumpkin")
    {
        return Some(("Axe", ""));
    }
    if path.contains("dirt")
        || path.contains("grass_block")
        || path.contains("sand")
        || path.contains("gravel")
        || path.contains("clay")
        || path.contains("farmland")
        || path.contains("mud")
        || path.contains("podzol")
        || path.contains("mycelium")
        || path.contains("soul_sand")
        || path.contains("soul_soil")
        || path.contains("snow")
    {
        return Some(("Shovel", ""));
    }
    if path.contains("leaves")
        || path.contains("hay_block")
        || path.contains("sculk")
        || path.contains("sponge")
        || path.contains("target")
        || path.contains("wart_block")
        || path.contains("moss")
    {
        return Some(("Hoe", ""));
    }
    if path.contains("wool") {
        return Some(("Shears", ""));
    }
    None
}

/// Evaluate whether a held item ID satisfies `(tool, min_tier)`.
pub fn can_harvest_with(held_item_id: Option<&str>, tool: &str, min_tier: &str) -> bool {
    let required_rank = tier_rank(min_tier);
    if required_rank == 0 {
        return true;
    }
    let Some(item) = held_item_id else {
        return false;
    };
    let (_, path) = split_id(item);
    let lower_tool = tool.to_ascii_lowercase();
    if !path.ends_with(&format!("_{lower_tool}")) {
        return false;
    }
    let item_tier = path.strip_suffix(&format!("_{lower_tool}")).unwrap_or("");
    tier_rank(item_tier) >= required_rank
}

fn tier_rank(tier: &str) -> u8 {
    match tier.to_ascii_lowercase().as_str() {
        "" => 0,
        "wood" | "wooden" | "gold" | "golden" => 1,
        "stone" => 2,
        "iron" | "copper" => 3,
        "diamond" => 4,
        "netherite" => 5,
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_number_formatting() {
        assert_eq!(format_compact(0), "0");
        assert_eq!(format_compact(999), "999");
        assert_eq!(format_compact(1_000), "1k");
        assert_eq!(format_compact(12_500), "12.5k");
        assert_eq!(format_compact(100_000), "100k");
        assert_eq!(format_compact(1_250_000), "1.2M");
        assert_eq!(format_energy(12_500, 100_000), "12.5k / 100k FE");
        assert_eq!(format_fluid_amount(4_000, 8_000), "4k / 8k mB");
    }

    #[test]
    fn humanize_and_hex_color() {
        assert_eq!(humanize_id("minecraft:oak_planks"), "Oak Planks");
        assert_eq!(humanize_id("mob_grinding_utils:xp_tank"), "XP Tank");
        assert_eq!(parse_hex_color("#4CAF50"), Some(0xFF4C_AF50));
        assert_eq!(parse_hex_color("#80112233"), Some(0x8011_2233));
        assert_eq!(parse_hex_color("bad"), None);
    }

    #[test]
    fn harvest_tier_matching() {
        assert_eq!(guess_harvest_info("minecraft:obsidian"), Some(("Pickaxe", "Diamond")));
        assert!(can_harvest_with(Some("minecraft:diamond_pickaxe"), "Pickaxe", "Diamond"));
        assert!(can_harvest_with(Some("minecraft:netherite_pickaxe"), "Pickaxe", "Diamond"));
        assert!(!can_harvest_with(Some("minecraft:iron_pickaxe"), "Pickaxe", "Diamond"));
        assert!(can_harvest_with(None, "Axe", ""));
    }

    #[test]
    fn note_block_bounds() {
        assert_eq!(note_name(0), "F#3");
        assert_eq!(note_name(6), "C4");
        assert_eq!(note_name(24), "F#5");
        assert_eq!(note_name(99), "F#5");
    }
}
