//! Clean, crisp HUD tooltip renderer for Open WAILA (`open_waila:tooltip`).

use mod_api::{ClientHost, DrawContext, Identifier};

use crate::config::{HudPosition, WailaConfig};
use crate::format::{format_compact, format_energy, format_fluid_amount, humanize_id, truncate_chars};
use crate::protocol::{BarInfo, EnergyInfo, FluidInfo, ItemSummary, face_code_name};

// Palette (inspired by modern slate HUD cards; 100% original).
const COL_BG_RGB: u32 = 0x10_1622;
const COL_BORDER: u32 = 0xD0_4A6084;
const COL_BORDER_INNER: u32 = 0x40_8AA8D4;
const COL_ACCENT: u32 = 0xFF_38BDF8;
const COL_TITLE: u32 = 0xFF_F1F5F9;
const COL_MOD: u32 = 0xFF_60A5FA;
const COL_META: u32 = 0xFF_94A3B8;
const COL_TEXT: u32 = 0xFF_CBD5E1;
const COL_GOOD: u32 = 0xFF_4ADE80;
const COL_BAD: u32 = 0xFF_F87171;
const COL_WARN: u32 = 0xFF_FBBF24;
const COL_BAR_BG: u32 = 0xCC_090D14;
const COL_BAR_BORDER: u32 = 0xAA_334155;
const COL_ENERGY: u32 = 0xFF_EF4444;
const COL_WATER: u32 = 0xFF_3B82F6;
const COL_LAVA: u32 = 0xFF_F97316;
const COL_HEALTH: u32 = 0xFF_EF4444;

/// A fully resolved tooltip frame ready to draw in GUI pixels.
#[derive(Clone, Debug, Default)]
pub struct TooltipCard {
    pub icon_item_id: Option<String>,
    pub icon_fluid_id: Option<String>,
    pub title: String,
    pub mod_name: String,
    pub registry_id: String,
    pub coords: Option<[i32; 3]>,
    pub harvest_line: Option<(bool, String)>,
    pub breaking_progress: Option<f32>,
    pub locked: bool,
    pub lines: Vec<String>,
    pub detail_lines: Vec<String>,
    pub bars: Vec<BarInfo>,
    pub energy: Option<EnergyInfo>,
    pub fluids: Vec<FluidInfo>,
    pub items: Vec<ItemSummary>,
    pub health: Option<(f32, f32, f32)>, // (current, max, absorption)
    pub show_details: bool,
}

/// Draw `card` onto `draw` using the active [`WailaConfig`].
pub fn draw_tooltip(
    draw: &mut dyn DrawContext,
    host: &dyn ClientHost,
    card: &TooltipCard,
    cfg: &WailaConfig,
) {
    let [screen_w, _screen_h] = draw.size();
    let scale = cfg.scale.clamp(0.7, 1.5);
    let pad = 6.0_f32;
    let icon_size = if card.icon_item_id.is_some() || card.icon_fluid_id.is_some() {
        18.0_f32
    } else {
        0.0_f32
    };
    let text_x_offset = if icon_size > 0.0 { icon_size + 6.0 } else { 0.0 };

    // Measure card content width.
    let mut content_w = (draw.text_width(&card.title) + text_x_offset).max(116.0);
    if cfg.show_mod_name && !card.mod_name.is_empty() {
        content_w = content_w.max(draw.text_width(&card.mod_name) + text_x_offset);
    }
    if cfg.show_registry_id && !card.registry_id.is_empty() {
        content_w = content_w.max(draw.text_width(&card.registry_id) * 0.85);
    }
    if cfg.show_coords
        && let Some([x, y, z]) = card.coords
    {
        let c = format!("XYZ: {x}, {y}, {z}");
        content_w = content_w.max(draw.text_width(&c) * 0.85);
    }
    if let Some((_, ref h_text)) = card.harvest_line
        && cfg.show_harvest
    {
        content_w = content_w.max(draw.text_width(h_text) + 12.0);
    }
    for line in &card.lines {
        content_w = content_w.max(draw.text_width(&truncate_chars(line, 44)));
    }
    if card.show_details {
        for line in &card.detail_lines {
            content_w = content_w.max(draw.text_width(&truncate_chars(line, 44)));
        }
    }
    for bar in &card.bars {
        content_w = content_w.max(draw.text_width(&bar.label) + 16.0);
    }
    if cfg.show_energy
        && let Some(ref e) = card.energy
    {
        let label = energy_bar_label(e);
        content_w = content_w.max(draw.text_width(&label) + 16.0);
    }
    if cfg.show_fluids {
        for f in &card.fluids {
            let label = fluid_bar_label(f);
            content_w = content_w.max(draw.text_width(&label) + 20.0);
        }
    }

    let max_items_shown = if card.show_details { 27 } else { 9 };
    let items_to_draw = if cfg.show_contents && !card.locked {
        card.items.len().min(max_items_shown)
    } else {
        0
    };
    let item_cols = 9usize;
    let item_rows = if items_to_draw > 0 {
        items_to_draw.div_ceil(item_cols)
    } else {
        0
    };
    if item_rows > 0 {
        content_w = content_w.max((items_to_draw.min(item_cols) as f32) * 18.0);
    }

    let unscaled_w = (content_w + pad * 2.0).min(260.0);

    // Measure card content height.
    let header_h = (if cfg.show_mod_name && !card.mod_name.is_empty() {
        20.0_f32
    } else {
        12.0_f32
    })
    .max(icon_size);

    let mut unscaled_h = pad + 2.0 + header_h + 2.0; // accent stripe + header
    if cfg.show_registry_id && !card.registry_id.is_empty() {
        unscaled_h += 9.0;
    }
    if cfg.show_coords && card.coords.is_some() {
        unscaled_h += 9.0;
    }
    if card.locked {
        unscaled_h += 10.0;
    }
    if let Some((cur, max, _)) = card.health
        && max > 0.0
        && cur >= 0.0
    {
        unscaled_h += 12.0;
    }
    if cfg.show_harvest && card.harvest_line.is_some() {
        unscaled_h += 10.0;
    }
    if card.breaking_progress.is_some() {
        unscaled_h += 11.0;
    }
    if cfg.show_energy && card.energy.is_some() {
        unscaled_h += 13.0;
    }
    if cfg.show_fluids {
        unscaled_h += (card.fluids.len().min(3) as f32) * 13.0;
    }
    unscaled_h += (card.bars.len().min(4) as f32) * 13.0;
    unscaled_h += (card.lines.len().min(8) as f32) * 10.0;
    if card.show_details {
        unscaled_h += (card.detail_lines.len().min(8) as f32) * 10.0;
    }
    if item_rows > 0 {
        unscaled_h += (item_rows as f32) * 18.0 + 3.0;
    }
    unscaled_h += pad;

    let card_w = unscaled_w * scale;
    let margin = 8.0_f32;
    let origin_x = match cfg.position {
        HudPosition::TopCenter => ((screen_w - card_w) * 0.5).max(margin),
        HudPosition::TopLeft => margin,
        HudPosition::TopRight => (screen_w - card_w - margin).max(margin),
    };
    let origin_y = 6.0_f32;

    let s = |v: f32| v * scale;
    let sx = |v: f32| origin_x + v * scale;
    let sy = |v: f32| origin_y + v * scale;

    // Background with configured opacity.
    let alpha = ((cfg.opacity.clamp(0.25, 1.0)) * 255.0).round() as u32;
    let bg = (alpha << 24) | COL_BG_RGB;
    draw.fill([origin_x, origin_y, card_w, s(unscaled_h)], bg);

    // Subtle 1px outer border & top accent bar.
    let b = s(1.0).max(0.75);
    draw.fill([origin_x, origin_y, card_w, b], COL_BORDER);
    draw.fill([origin_x, sy(unscaled_h) - b, card_w, b], COL_BORDER);
    draw.fill([origin_x, origin_y, b, s(unscaled_h)], COL_BORDER);
    draw.fill([origin_x + card_w - b, origin_y, b, s(unscaled_h)], COL_BORDER);
    draw.fill([sx(1.0), sy(1.0), card_w - s(2.0), s(2.0)], COL_ACCENT);
    draw.fill(
        [sx(1.0), sy(3.0), card_w - s(2.0), b],
        COL_BORDER_INNER,
    );

    let mut cy = pad + 2.0;

    // Icon.
    if let Some(ref item_id) = card.icon_item_id
        && let Ok(ident) = Identifier::parse(item_id)
        && let Some(key) = host.item_key(&ident)
    {
        draw.item(key, [sx(pad), sy(cy + 1.0)], s(16.0));
    } else if let Some(ref fluid_id) = card.icon_fluid_id {
        draw.fluid(fluid_id, [sx(pad), sy(cy + 1.0)], s(16.0));
    }

    // Header: Title + Mod Name (blue italics effect via tint).
    let tx = pad + text_x_offset;
    let title = truncate_chars(&card.title, 34);
    draw.text_scaled(&title, [sx(tx), sy(cy)], COL_TITLE, true, scale);
    if cfg.show_mod_name && !card.mod_name.is_empty() {
        draw.text_scaled(
            &truncate_chars(&card.mod_name, 30),
            [sx(tx), sy(cy + 10.0)],
            COL_MOD,
            true,
            scale * 0.9,
        );
    }
    cy += header_h + 2.0;

    // Optional registry ID (off by default).
    if cfg.show_registry_id && !card.registry_id.is_empty() {
        draw.text_scaled(
            &truncate_chars(&card.registry_id, 42),
            [sx(pad), sy(cy)],
            COL_META,
            true,
            scale * 0.8,
        );
        cy += 9.0;
    }

    // Optional coordinates (off by default).
    if cfg.show_coords
        && let Some([x, y, z]) = card.coords
    {
        draw.text_scaled(
            &format!("XYZ: {x}, {y}, {z}"),
            [sx(pad), sy(cy)],
            COL_META,
            true,
            scale * 0.8,
        );
        cy += 9.0;
    }

    // Locked container badge.
    if card.locked {
        draw.text_scaled("Locked", [sx(pad), sy(cy)], COL_WARN, true, scale * 0.9);
        cy += 10.0;
    }

    let bar_w = unscaled_w - pad * 2.0;

    // Entity health bar.
    if let Some((cur, max, absorption)) = card.health
        && max > 0.0
        && cur >= 0.0
    {
        let label = if absorption > 0.1 {
            format!("HP: {:.0}/{:.0} (+{:.0})", cur, max, absorption)
        } else {
            format!("HP: {:.0}/{:.0}", cur, max)
        };
        draw_bar(
            draw,
            sx(pad),
            sy(cy),
            s(bar_w),
            s(10.0),
            (cur / max).clamp(0.0, 1.0),
            COL_HEALTH,
            &label,
            scale * 0.8,
        );
        cy += 12.0;
    }

    // Harvestability line (`✓` / `✗` + required tool & tier).
    if cfg.show_harvest
        && let Some((ok, ref h_text)) = card.harvest_line
    {
        let glyph = if ok { "✓ " } else { "✗ " };
        let col = if ok { COL_GOOD } else { COL_BAD };
        draw.text_scaled(glyph, [sx(pad), sy(cy)], col, true, scale * 0.9);
        let gw = draw.text_width(glyph) * 0.9;
        draw.text_scaled(h_text, [sx(pad + gw), sy(cy)], col, true, scale * 0.9);
        cy += 10.0;
    }

    // Live mining progress bar.
    if let Some(prog) = card.breaking_progress {
        let pct = (prog.clamp(0.0, 1.0) * 100.0).round() as u32;
        draw_bar(
            draw,
            sx(pad),
            sy(cy),
            s(bar_w),
            s(9.0),
            prog.clamp(0.0, 1.0),
            COL_ACCENT,
            &format!("Mining: {pct}%"),
            scale * 0.78,
        );
        cy += 11.0;
    }

    // Energy capability bar.
    if cfg.show_energy
        && let Some(ref e) = card.energy
        && e.capacity > 0
    {
        let frac = (e.stored as f32 / e.capacity as f32).clamp(0.0, 1.0);
        let label = energy_bar_label(e);
        draw_bar(
            draw,
            sx(pad),
            sy(cy),
            s(bar_w),
            s(10.0),
            frac,
            COL_ENERGY,
            &label,
            scale * 0.78,
        );
        cy += 13.0;
    }

    // Fluid bars.
    if cfg.show_fluids {
        for fluid in card.fluids.iter().take(3) {
            let frac = if fluid.capacity > 0 {
                (fluid.amount as f32 / fluid.capacity as f32).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let color = fluid_bar_color(&fluid.fluid_id);
            let label = fluid_bar_label(fluid);
            draw_bar(
                draw,
                sx(pad),
                sy(cy),
                s(bar_w),
                s(10.0),
                frac,
                color,
                &label,
                scale * 0.78,
            );
            cy += 13.0;
        }
    }

    // Custom / vanilla progress bars.
    for bar in card.bars.iter().take(4) {
        let frac = if bar.max > 0.0 {
            (bar.value / bar.max).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        draw_bar(
            draw,
            sx(pad),
            sy(cy),
            s(bar_w),
            s(10.0),
            frac,
            bar.color,
            &bar.label,
            scale * 0.78,
        );
        cy += 13.0;
    }

    // Standard body lines.
    for line in card.lines.iter().take(8) {
        draw.text_scaled(
            &truncate_chars(line, 44),
            [sx(pad), sy(cy)],
            COL_TEXT,
            true,
            scale * 0.88,
        );
        cy += 10.0;
    }

    // Shift-expanded detail lines.
    if card.show_details {
        for line in card.detail_lines.iter().take(8) {
            draw.text_scaled(
                &truncate_chars(line, 44),
                [sx(pad), sy(cy)],
                COL_META,
                true,
                scale * 0.85,
            );
            cy += 10.0;
        }
    }

    // Container item icon grid.
    if item_rows > 0 {
        cy += 2.0;
        for (idx, item) in card.items.iter().take(max_items_shown).enumerate() {
            let col = idx % item_cols;
            let row = idx / item_cols;
            let ix = pad + (col as f32) * 18.0;
            let iy = cy + (row as f32) * 18.0;
            if let Ok(ident) = Identifier::parse(&item.item_id)
                && let Some(key) = host.item_key(&ident)
            {
                draw.item(key, [sx(ix), sy(iy)], s(16.0));
            }
            if item.count > 1 {
                let c_str = format_compact(u64::from(item.count));
                draw.text_scaled(
                    &c_str,
                    [sx(ix + 1.0), sy(iy + 9.0)],
                    COL_TITLE,
                    true,
                    scale * 0.7,
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_bar(
    draw: &mut dyn DrawContext,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    fraction: f32,
    color: u32,
    label: &str,
    label_scale: f32,
) {
    draw.fill([x, y, w, h], COL_BAR_BG);
    let fill_w = (w - 2.0).max(0.0) * fraction.clamp(0.0, 1.0);
    if fill_w > 0.5 {
        draw.fill([x + 1.0, y + 1.0, fill_w, (h - 2.0).max(1.0)], color);
    }
    // Crisp 1px border.
    draw.fill([x, y, w, 1.0], COL_BAR_BORDER);
    draw.fill([x, y + h - 1.0, w, 1.0], COL_BAR_BORDER);
    draw.fill([x, y, 1.0, h], COL_BAR_BORDER);
    draw.fill([x + w - 1.0, y, 1.0, h], COL_BAR_BORDER);
    if !label.is_empty() {
        draw.text_scaled(label, [x + 3.0, y + 1.0], COL_TITLE, true, label_scale);
    }
}

fn energy_bar_label(e: &EnergyInfo) -> String {
    let base = format_energy(e.stored, e.capacity);
    let face = face_code_name(e.face);
    if face.is_empty() {
        base
    } else {
        format!("{base} ({face})")
    }
}

fn fluid_bar_label(f: &FluidInfo) -> String {
    format!(
        "{}: {}",
        humanize_id(&f.fluid_id),
        format_fluid_amount(f.amount, f.capacity)
    )
}

fn fluid_bar_color(fluid_id: &str) -> u32 {
    if fluid_id.contains("lava") {
        COL_LAVA
    } else if fluid_id.contains("water") {
        COL_WATER
    } else if fluid_id.contains("xp") {
        0xFF_84CC16
    } else {
        0xFF_38BDF8
    }
}
