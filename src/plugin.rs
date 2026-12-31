//! Zero-coupling `open_waila` NBT plugin contract + built-in adapters for first-party mods.

use mod_api::{Compound, Tag};

use crate::format::{format_compact, humanize_id, parse_hex_color};
use crate::protocol::{BarInfo, FluidInfo};

const DEFAULT_BAR_COLOR: u32 = 0xFF4C_AF50;
const MAX_PLUGIN_LINES: usize = 8;
const MAX_PLUGIN_BARS: usize = 4;

/// Extracted tooltip contribution from either the standard `open_waila` NBT compound
/// or a built-in first-party mod adapter.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PluginData {
    pub title_override: Option<String>,
    pub lines: Vec<String>,
    pub detail_lines: Vec<String>,
    pub bars: Vec<BarInfo>,
    pub fluids: Vec<FluidInfo>,
    pub hide_contents: bool,
    pub hide_default: bool,
}

/// Extract custom tooltip data from a block entity's NBT compound.
/// If the standard `"open_waila"` compound is present, it takes priority.
pub fn extract_plugin_data(block_id: &str, nbt: &Compound) -> PluginData {
    if let Some(Tag::Compound(section)) = nbt_get(nbt, "open_waila") {
        return parse_standard_section(section);
    }
    extract_builtin_adapter(block_id, nbt)
}

fn parse_standard_section(section: &Compound) -> PluginData {
    let mut data = PluginData {
        title_override: get_string(section, "title"),
        hide_contents: get_bool(section, "hide_contents"),
        hide_default: get_bool(section, "hide_default"),
        ..Default::default()
    };

    if let Some(Tag::List(list)) = nbt_get(section, "lines") {
        for tag in list.iter().take(MAX_PLUGIN_LINES) {
            if let Tag::String(s) = tag {
                let text = s.to_string_lossy();
                if !text.is_empty() {
                    data.lines.push(text);
                }
            }
        }
    }

    if let Some(Tag::List(list)) = nbt_get(section, "detail_lines") {
        for tag in list.iter().take(MAX_PLUGIN_LINES) {
            if let Tag::String(s) = tag {
                let text = s.to_string_lossy();
                if !text.is_empty() {
                    data.detail_lines.push(text);
                }
            }
        }
    }

    if let Some(Tag::Compound(bar)) = nbt_get(section, "bar")
        && let Some(parsed) = parse_bar(bar)
    {
        data.bars.push(parsed);
    }

    if let Some(Tag::List(list)) = nbt_get(section, "bars") {
        for tag in list {
            if data.bars.len() >= MAX_PLUGIN_BARS {
                break;
            }
            if let Tag::Compound(bar) = tag
                && let Some(parsed) = parse_bar(bar)
            {
                data.bars.push(parsed);
            }
        }
    }

    data
}

fn parse_bar(compound: &Compound) -> Option<BarInfo> {
    let max = get_f64(compound, "max")?;
    if !max.is_finite() || max <= 0.0 {
        return None;
    }
    let value = get_f64(compound, "value").unwrap_or(0.0).clamp(0.0, max);
    let label = get_string(compound, "label").unwrap_or_default();
    let color = get_string(compound, "color")
        .as_deref()
        .and_then(parse_hex_color)
        .unwrap_or(DEFAULT_BAR_COLOR);
    Some(BarInfo {
        label,
        value,
        max,
        color,
    })
}

fn extract_builtin_adapter(block_id: &str, nbt: &Compound) -> PluginData {
    let mut out = PluginData::default();
    let ns = block_id.split(':').next().unwrap_or("minecraft");

    match ns {
        "exdeorum" => {
            if let Some(fluid) = get_string(nbt, "ex_fluid")
                && !fluid.is_empty()
            {
                let amt = get_u64(nbt, "ex_fluid_amt").unwrap_or(0);
                out.fluids.push(FluidInfo {
                    fluid_id: fluid,
                    amount: amt,
                    capacity: 1_000,
                });
            }
            if let Some(compost) = get_u64(nbt, "ex_compost")
                && compost > 0
            {
                out.bars.push(BarInfo {
                    label: format!("Compost: {compost}/1000"),
                    value: compost as f64,
                    max: 1_000.0,
                    color: 0xFF8D_6E63,
                });
            }
            if let Some(progress) = get_u64(nbt, "ex_progress")
                && progress > 0
            {
                let pct = ((progress * 100) / 1_000).min(100);
                out.bars.push(BarInfo {
                    label: format!("Progress: {pct}%"),
                    value: progress.min(1_000) as f64,
                    max: 1_000.0,
                    color: 0xFF4C_AF50,
                });
            }
            if let Some(output) = get_string(nbt, "ex_output")
                && !output.is_empty()
            {
                out.lines.push(format!("Output: {}", humanize_id(&output)));
            }
            if let Some(solids) = get_u64(nbt, "ex_solids")
                && solids > 0
            {
                let what = get_string(nbt, "ex_solid_block")
                    .map(|b| humanize_id(&b))
                    .unwrap_or_else(|| "Solids".to_owned());
                out.lines.push(format!("{what}: {solids}"));
            }
            if let Some(mesh) = get_string(nbt, "ex_mesh")
                && !mesh.is_empty()
            {
                out.lines.push(format!("Mesh: {}", humanize_id(&mesh)));
            }
            if let Some(contents) = get_string(nbt, "ex_contents")
                && !contents.is_empty()
            {
                out.lines.push(format!("Sieving: {}", humanize_id(&contents)));
            }
            if let Some(bites) = get_u64(nbt, "ex_bites") {
                out.lines.push(format!("Bites Left: {}", 6u64.saturating_sub(bites)));
            }
        }
        "cobblegen" => {
            if let Some(stored) = get_u64(nbt, "cg_stored") {
                out.lines
                    .push(format!("Stored Cobble: {}", format_compact(stored)));
            }
        }
        "mob_grinding_utils" => {
            if let Some(xp) = get_u64(nbt, "mgu_xp") {
                out.fluids.push(FluidInfo {
                    fluid_id: "mob_grinding_utils:fluid_xp".to_owned(),
                    amount: xp,
                    capacity: xp.max(10_000),
                });
            }
            if let Some(kills) = get_u64(nbt, "mgu_kills") {
                out.lines.push(format!("Kills: {}", format_compact(kills)));
            }
            if let Some(open) = nbt_get(nbt, "mgu_open").and_then(tag_as_bool) {
                out.lines
                    .push(format!("State: {}", if open { "Open" } else { "Closed" }));
            }
            if let Some(items) = get_u64(nbt, "mgu_stored_items")
                && items > 0
            {
                out.lines.push(format!("Buffered Items: {items}"));
            }
        }
        "botanypots" => {
            if let Some(soil) = get_string(nbt, "bp_soil")
                && !soil.is_empty()
            {
                out.lines.push(format!("Soil: {}", humanize_id(&soil)));
            }
            if let Some(crop) = get_string(nbt, "bp_crop")
                && !crop.is_empty()
            {
                out.lines.push(format!("Crop: {}", humanize_id(&crop)));
            }
            if let (Some(growth), Some(req)) = (get_f64(nbt, "bp_growth"), get_f64(nbt, "bp_required"))
                && req > 0.0
            {
                let pct = ((growth / req) * 100.0).clamp(0.0, 100.0).round() as u32;
                out.bars.push(BarInfo {
                    label: format!("Growth: {pct}%"),
                    value: growth.clamp(0.0, req),
                    max: req,
                    color: 0xFF66_BB6A,
                });
            }
            if nbt_get(nbt, "bp_valid").and_then(tag_as_bool) == Some(false) {
                out.detail_lines.push("Invalid soil for crop".to_owned());
            }
        }
        "hostile_neural_networks" => {
            if let Some(progress) = get_f64(nbt, "hnn_progress")
                && progress > 0.0
            {
                let max = 300.0;
                let pct = ((progress / max) * 100.0).clamp(0.0, 100.0).round() as u32;
                out.bars.push(BarInfo {
                    label: format!("Simulation: {pct}%"),
                    value: progress.clamp(0.0, max),
                    max,
                    color: 0xFF38_BDF8,
                });
            }
            if let Some(sel) = get_i64(nbt, "hnn_sel")
                && sel >= 0
            {
                out.detail_lines.push(format!("Selected Output: #{sel}"));
            }
        }
        "drawers" => {
            if let Some(item) = get_string(nbt, "sd_item")
                && !item.is_empty()
            {
                let count = get_u64(nbt, "sd_count").unwrap_or(0);
                out.lines.push(format!(
                    "{}: {}",
                    humanize_id(&item),
                    format_compact(count)
                ));
            } else {
                out.lines.push("Empty Drawer".to_owned());
            }
            let mut flags = Vec::new();
            if get_bool(nbt, "sd_locked") {
                flags.push("Locked");
            }
            if get_bool(nbt, "sd_void") || get_bool(nbt, "sd_void_installed") {
                flags.push("Void");
            }
            if !flags.is_empty() {
                out.lines.push(flags.join(" · "));
            }
            if let Some(upg) = get_u64(nbt, "sd_upgrades")
                && upg > 0
            {
                out.detail_lines.push(format!("Upgrades: {upg}"));
            }
        }
        "trashcans" => {
            if let Some(voided) = get_u64(nbt, "tc_voided_items") {
                out.lines
                    .push(format!("Voided Items: {}", format_compact(voided)));
            }
            if let Some(voided_e) = get_u64(nbt, "tc_voided_energy") {
                out.lines
                    .push(format!("Voided Energy: {} FE", format_compact(voided_e)));
            }
        }
        "compact_machines" => {
            if let Some(tier) = get_string(nbt, "cm_tier")
                && !tier.is_empty()
            {
                out.lines.push(format!("Tier: {}", humanize_id(&tier)));
            }
            if let Some(size) = get_u64(nbt, "cm_size") {
                out.lines.push(format!("Room Size: {size}×{size}×{size}"));
            }
            if let Some(room) = get_i64(nbt, "cm_room_id")
                && room >= 0
            {
                out.detail_lines.push(format!("Room ID: {room}"));
            }
            if let Some(mode) = get_string(nbt, "cm_mode")
                && !mode.is_empty()
            {
                out.lines.push(format!("Tunnel Mode: {}", humanize_id(&mode)));
            }
            if let Some(face) = get_string(nbt, "cm_face")
                && !face.is_empty()
            {
                out.detail_lines.push(format!("Linked Face: {}", humanize_id(&face)));
            }
        }
        "lootbags" => {
            if let Some(pts) = get_u64(nbt, "lb_points") {
                out.lines.push(format!("Recycle Points: {pts}"));
            }
            if let Some(fill) = get_u64(nbt, "lb_fill")
                && fill > 0
            {
                out.bars.push(BarInfo {
                    label: format!("Opening: {fill}%"),
                    value: fill.min(100) as f64,
                    max: 100.0,
                    color: 0xFFFB_BF24,
                });
            }
        }
        "chance_cubes" => {
            if let Some(chance) = get_i64(nbt, "cc_chance") {
                out.lines.push(format!("Chance: {chance:+}"));
            }
        }
        _ => {}
    }

    out
}

pub fn nbt_get<'a>(nbt: &'a Compound, key: &str) -> Option<&'a Tag> {
    nbt.get(&key.into())
}

pub fn get_string(nbt: &Compound, key: &str) -> Option<String> {
    match nbt_get(nbt, key) {
        Some(Tag::String(s)) => Some(s.to_string_lossy()),
        _ => None,
    }
}

pub fn get_i64(nbt: &Compound, key: &str) -> Option<i64> {
    match nbt_get(nbt, key)? {
        Tag::Byte(v) => Some(i64::from(*v)),
        Tag::Short(v) => Some(i64::from(*v)),
        Tag::Int(v) => Some(i64::from(*v)),
        Tag::Long(v) => Some(*v),
        _ => None,
    }
}

pub fn get_u64(nbt: &Compound, key: &str) -> Option<u64> {
    get_i64(nbt, key).and_then(|v| u64::try_from(v).ok())
}

pub fn get_f64(nbt: &Compound, key: &str) -> Option<f64> {
    match nbt_get(nbt, key)? {
        Tag::Byte(v) => Some(f64::from(*v)),
        Tag::Short(v) => Some(f64::from(*v)),
        Tag::Int(v) => Some(f64::from(*v)),
        Tag::Long(v) => Some(*v as f64),
        Tag::Float(v) => Some(f64::from(*v)),
        Tag::Double(v) => Some(f64::from_bits(*v)),
        _ => None,
    }
}

pub fn get_bool(nbt: &Compound, key: &str) -> bool {
    nbt_get(nbt, key).and_then(tag_as_bool).unwrap_or(false)
}

fn tag_as_bool(tag: &Tag) -> Option<bool> {
    match tag {
        Tag::Byte(v) => Some(*v != 0),
        Tag::Short(v) => Some(*v != 0),
        Tag::Int(v) => Some(*v != 0),
        Tag::Long(v) => Some(*v != 0),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_open_waila_compound() {
        let mut bar = Compound::new();
        bar.insert("label".into(), Tag::String("Infesting".into()));
        bar.insert("value".into(), Tag::Int(68));
        bar.insert("max".into(), Tag::Int(100));
        bar.insert("color".into(), Tag::String("#4CAF50".into()));

        let mut section = Compound::new();
        section.insert("title".into(), Tag::String("Infested Leaves".into()));
        section.insert(
            "lines".into(),
            Tag::List(vec![Tag::String("Progress: 68%".into())]),
        );
        section.insert("bar".into(), Tag::Compound(bar));
        section.insert("hide_contents".into(), Tag::Byte(1));

        let mut root = Compound::new();
        root.insert("open_waila".into(), Tag::Compound(section));

        let data = extract_plugin_data("exdeorum:oak_barrel", &root);
        assert_eq!(data.title_override.as_deref(), Some("Infested Leaves"));
        assert_eq!(data.lines, vec!["Progress: 68%"]);
        assert_eq!(data.bars.len(), 1);
        assert_eq!(data.bars[0].color, 0xFF4C_AF50);
        assert!(data.hide_contents);
    }

    #[test]
    fn parses_exdeorum_and_botanypots_adapters() {
        let mut ex = Compound::new();
        ex.insert("ex_fluid".into(), Tag::String("minecraft:water".into()));
        ex.insert("ex_fluid_amt".into(), Tag::Int(750));
        ex.insert("ex_progress".into(), Tag::Int(500));
        let ex_data = extract_plugin_data("exdeorum:oak_barrel", &ex);
        assert_eq!(ex_data.fluids.len(), 1);
        assert_eq!(ex_data.fluids[0].amount, 750);
        assert_eq!(ex_data.bars[0].label, "Progress: 50%");

        let mut bp = Compound::new();
        bp.insert("bp_soil".into(), Tag::String("minecraft:dirt".into()));
        bp.insert("bp_crop".into(), Tag::String("minecraft:wheat".into()));
        bp.insert("bp_growth".into(), Tag::Int(3));
        bp.insert("bp_required".into(), Tag::Int(4));
        let bp_data = extract_plugin_data("botanypots:terracotta_botany_pot", &bp);
        assert_eq!(bp_data.bars[0].label, "Growth: 75%");
    }
}
