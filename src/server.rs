//! Server-side block, container, capability, and NBT inspection.

use std::collections::BTreeMap;

use mod_api::{Compound, Direction, ENERGY, FLUIDS, ITEMS, LevelRef, PlayerRef, ServerHost, Tag};

use crate::format::humanize_id;
use crate::plugin::{extract_plugin_data, get_i64, get_string, get_u64, nbt_get};
use crate::protocol::{
    BarInfo, EnergyInfo, FluidInfo, InspectRequest, InspectResponse, ItemSummary, face_from_code,
};

/// Maximum allowed inspection distance in blocks.
pub const MAX_INSPECT_RANGE: f64 = 24.0;
const MAX_INSPECT_RANGE_SQ: f64 = MAX_INSPECT_RANGE * MAX_INSPECT_RANGE;

/// Build an [`InspectResponse`] for a player's inspection request.
/// Returns `None` if the player is missing, out of range (> 24 blocks), or the chunk isn't loaded.
pub fn inspect_block(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    req: &InspectRequest,
) -> Option<InspectResponse> {
    let p_pos = player.entity().position(host)?;
    let dx = f64::from(req.pos[0]) + 0.5 - p_pos[0];
    let dy = f64::from(req.pos[1]) + 0.5 - p_pos[1];
    let dz = f64::from(req.pos[2]) + 0.5 - p_pos[2];
    if dx * dx + dy * dy + dz * dz > MAX_INSPECT_RANGE_SQ {
        return None;
    }

    let dim = player.dimension(host)?;
    let level = host.level(&dim.to_string())?;
    let block_key = level.block(host, req.pos)?;
    let block_id = block_key.id(host);
    let face = face_from_code(req.face);

    let mut resp = InspectResponse {
        pos: req.pos,
        ..Default::default()
    };

    let mut hide_contents = false;
    let mut hide_default = false;
    let mut has_vanilla_items = false;

    if let Some(be) = host.block_entity(level, req.pos) {
        resp.custom_name = be.name(host);
        resp.locked = be.lock(host).is_some();

        if let Some(nbt) = be.data(host) {
            let plugin = extract_plugin_data(&block_id, &nbt);
            resp.title_override = plugin.title_override;
            resp.lines.extend(plugin.lines);
            resp.detail_lines.extend(plugin.detail_lines);
            resp.bars.extend(plugin.bars);
            resp.fluids.extend(plugin.fluids);
            hide_contents = plugin.hide_contents;
            hide_default = plugin.hide_default;

            inspect_vanilla_be_nbt(&block_id, &nbt, &mut resp);

            if !resp.locked && !hide_contents && !has_vanilla_items {
                let (items, used, total) = extract_vanilla_items(&nbt);
                if !items.is_empty() {
                    resp.items = items;
                    resp.used_slots = used;
                    resp.total_slots = total;
                    has_vanilla_items = true;
                }
            }
        }
    }

    if !hide_default {
        inspect_energy(host, level, req.pos, face, req.face, &mut resp);
        if resp.fluids.is_empty() {
            inspect_fluids(host, level, req.pos, face, &mut resp);
        }
        if !resp.locked && !hide_contents && !has_vanilla_items {
            inspect_items_cap(host, level, req.pos, face, &mut resp);
        }
    }

    if !req.include_details {
        resp.detail_lines.clear();
    }

    Some(resp)
}

fn inspect_energy(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    face: Option<Direction>,
    face_code: u8,
    resp: &mut InspectResponse,
) {
    let cap = level
        .capability(host, &ENERGY, pos, face)
        .or_else(|| level.capability(host, &ENERGY, pos, None));
    if let Some(energy) = cap {
        let capacity = u64::from(energy.capacity(host));
        if capacity > 0 {
            resp.energy = Some(EnergyInfo {
                stored: u64::from(energy.amount(host)),
                capacity,
                face: face_code,
            });
        }
    }
}

fn inspect_fluids(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    face: Option<Direction>,
    resp: &mut InspectResponse,
) {
    let cap = level
        .capability(host, &FLUIDS, pos, face)
        .or_else(|| level.capability(host, &FLUIDS, pos, None));
    if let Some(handler) = cap {
        let count = handler.size(host).min(4);
        for slot in 0..count {
            if let Some(resource) = handler.resource(host, slot) {
                let amount = handler.amount(host, slot);
                let capacity = handler.capacity(host, slot, &resource);
                let fluid_id = match resource.fluid().key() {
                    Some(k) => k.id(host),
                    None => continue,
                };
                resp.fluids.push(FluidInfo {
                    fluid_id,
                    amount: u64::from(amount),
                    capacity: u64::from(capacity),
                });
            }
        }
    }
}

fn inspect_items_cap(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    face: Option<Direction>,
    resp: &mut InspectResponse,
) {
    let cap = level
        .capability(host, &ITEMS, pos, face)
        .or_else(|| level.capability(host, &ITEMS, pos, None));
    if let Some(handler) = cap {
        let size = handler.size(host);
        let mut counts: BTreeMap<String, u32> = BTreeMap::new();
        let mut used = 0u16;
        for slot in 0..size.min(108) {
            let amt = handler.amount(host, slot);
            if amt > 0
                && let Some(res) = handler.resource(host, slot)
            {
                used = used.saturating_add(1);
                let id = res.item().id(host);
                *counts.entry(id).or_insert(0) += amt;
            }
        }
        resp.total_slots = size.min(u16::MAX as usize) as u16;
        resp.used_slots = used;
        resp.items = counts
            .into_iter()
            .take(36)
            .map(|(item_id, count)| ItemSummary { item_id, count })
            .collect();
    }
}

fn inspect_vanilla_be_nbt(block_id: &str, nbt: &Compound, resp: &mut InspectResponse) {
    // Furnace / smoker / blast furnace progress & fuel.
    if let (Some(cook), Some(cook_total)) = (
        get_u64(nbt, "cooking_time_spent").or_else(|| get_u64(nbt, "CookTime")),
        get_u64(nbt, "cooking_total_time").or_else(|| get_u64(nbt, "CookTimeTotal")),
    ) && cook_total > 0
        && cook > 0
    {
        let pct = ((cook * 100) / cook_total).min(100);
        resp.bars.push(BarInfo {
            label: format!("Cooking: {pct}%"),
            value: cook.min(cook_total) as f64,
            max: cook_total as f64,
            color: 0xFFFF_9800,
        });
    }
    if let Some(lit) = get_u64(nbt, "lit_time_remaining").or_else(|| get_u64(nbt, "BurnTime"))
        && lit > 0
    {
        let max_lit = get_u64(nbt, "lit_total_time")
            .or_else(|| get_u64(nbt, "BurnTime"))
            .unwrap_or(lit)
            .max(lit);
        resp.bars.push(BarInfo {
            label: format!("Fuel: {}s", lit.div_ceil(20)),
            value: lit as f64,
            max: max_lit as f64,
            color: 0xFFFF_7043,
        });
    }

    // Brewing stand progress & fuel.
    if block_id.ends_with("brewing_stand") {
        if let Some(brew) = get_u64(nbt, "BrewTime")
            && brew > 0
            && brew <= 400
        {
            let elapsed = 400u64.saturating_sub(brew);
            let pct = (elapsed * 100) / 400;
            resp.bars.push(BarInfo {
                label: format!("Brewing: {pct}%"),
                value: elapsed as f64,
                max: 400.0,
                color: 0xFFAB_47BC,
            });
        }
        if let Some(fuel) = get_u64(nbt, "Fuel") {
            resp.lines.push(format!("Blaze Fuel: {fuel}/20"));
        }
    }

    // Spawner mob type.
    if block_id.ends_with("spawner")
        && let Some(Tag::Compound(spawn_data)) = nbt_get(nbt, "SpawnData")
        && let Some(Tag::Compound(entity)) = nbt_get(spawn_data, "entity")
        && let Some(mob_id) = get_string(entity, "id")
    {
        resp.lines.push(format!("Spawns: {}", humanize_id(&mob_id)));
    }

    // Beehive / bee nest bees.
    if (block_id.ends_with("beehive") || block_id.ends_with("bee_nest"))
        && let Some(Tag::List(bees)) = nbt_get(nbt, "bees").or_else(|| nbt_get(nbt, "Bees"))
    {
        resp.lines.push(format!("Bees: {}/3", bees.len()));
    }

    // Jukebox record.
    if block_id.ends_with("jukebox")
        && let Some(Tag::Compound(record)) = nbt_get(nbt, "RecordItem")
        && let Some(disc_id) = get_string(record, "id")
    {
        resp.lines.push(format!("Disc: {}", humanize_id(&disc_id)));
    }

    // Lectern page.
    if block_id.ends_with("lectern")
        && let Some(page) = get_i64(nbt, "Page")
        && page >= 0
    {
        resp.lines.push(format!("Page: {}", page + 1));
    }
}

fn extract_vanilla_items(nbt: &Compound) -> (Vec<ItemSummary>, u16, u16) {
    let Some(Tag::List(list)) = nbt_get(nbt, "Items") else {
        return (Vec::new(), 0, 0);
    };
    let mut counts: BTreeMap<String, u32> = BTreeMap::new();
    let mut used = 0u16;
    for tag in list {
        if let Tag::Compound(entry) = tag {
            let count = get_u64(entry, "count")
                .or_else(|| get_u64(entry, "Count"))
                .unwrap_or(0) as u32;
            if count > 0
                && let Some(id) = get_string(entry, "id")
            {
                used = used.saturating_add(1);
                *counts.entry(id).or_insert(0) += count;
            }
        }
    }
    let items = counts
        .into_iter()
        .take(36)
        .map(|(item_id, count)| ItemSummary { item_id, count })
        .collect();
    (items, used, used)
}
