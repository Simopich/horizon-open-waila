//! Open WAILA — clean-room, open-source (MIT) WAILA/Jade-style HUD inspector for Horizon 26.4.1.

pub mod config;
pub mod format;
pub mod plugin;
pub mod protocol;
pub mod render;
pub mod server;

use std::sync::{Arc, Mutex, OnceLock};

use mod_api::{
    BlockBreakingState, ClientHost, ClientTickPostEvent, CrosshairTarget, GuiLayer,
    GuiLayerDrawEvent, GuiLayerPlacement, HandlerThread, Hooks, HudMode, IPayloadContext,
    IPayloadHandler, InputKeyEvent, KeyAction, KeyRegistration, PayloadBytes, PayloadDeclaration,
    PayloadDirection, PayloadHandleError, PayloadId, PayloadProtocol, RegisterGuiLayersEvent,
    Registrar, RegistrationContext,
};

use config::{KEY_ENABLED, WailaConfig, read_config, register_settings};
use format::{can_harvest_with, guess_harvest_info, humanize_id, note_name, split_id};
use protocol::{
    InspectRequest, InspectResponse, PROTOCOL_VERSION, REQ_CHANNEL, RESP_CHANNEL, code_from_face,
};
use render::{TooltipCard, draw_tooltip};
use server::inspect_block;

const LAYER_ID: &str = "open_waila:tooltip";
const KEY_TOGGLE_ID: &str = "toggle";
const KEY_TOGGLE_DEFAULT: &str = "key.keyboard.k";
const REQUEST_INTERVAL_TICKS: u32 = 4;
const MAX_LOCAL_RANGE_SQ: f64 = server::MAX_INSPECT_RANGE * server::MAX_INSPECT_RANGE;

#[derive(Default)]
struct ClientState {
    tick_counter: u32,
    toggled_hidden: bool,
    shift_down: bool,
    last_requested_pos: Option<[i32; 3]>,
    last_requested_face: u8,
    last_requested_tick: u32,
    cached_resp: Option<InspectResponse>,
}

static CLIENT_STATE: OnceLock<Mutex<ClientState>> = OnceLock::new();

fn client_state() -> &'static Mutex<ClientState> {
    CLIENT_STATE.get_or_init(|| Mutex::new(ClientState::default()))
}

struct RequestHandler;

impl IPayloadHandler for RequestHandler {
    fn handle(
        &self,
        payload: PayloadBytes,
        ctx: &mut dyn IPayloadContext,
    ) -> Result<(), PayloadHandleError> {
        if ctx.flow() != PayloadDirection::ToServer {
            return Ok(());
        }
        let Some(req) = InspectRequest::decode(&payload.0) else {
            return Ok(());
        };
        let Ok(player) = ctx.player() else {
            return Ok(());
        };
        let Ok(server) = ctx.server_host() else {
            return Ok(());
        };
        let Some(resp) = inspect_block(server, player, &req) else {
            return Ok(());
        };
        let encoded = resp.encode();
        let _ = ctx.reply(&PayloadId(RESP_CHANNEL.to_owned()), PayloadBytes(encoded));
        Ok(())
    }
}

struct ResponseHandler;

impl IPayloadHandler for ResponseHandler {
    fn handle(
        &self,
        payload: PayloadBytes,
        ctx: &mut dyn IPayloadContext,
    ) -> Result<(), PayloadHandleError> {
        if ctx.flow() != PayloadDirection::ToClient {
            return Ok(());
        }
        if let Some(resp) = InspectResponse::decode(&payload.0)
            && let Ok(mut st) = client_state().lock()
        {
            st.cached_resp = Some(resp);
        }
        Ok(())
    }
}

#[derive(Default)]
struct OpenWailaMod;

#[mod_api::horizon_mod]
impl Hooks for OpenWailaMod {
    fn register(&self, registrar: &mut dyn Registrar, _cx: &RegistrationContext) {
        register_settings(registrar);
        registrar.register_key_mapping(KeyRegistration::new(KEY_TOGGLE_ID, KEY_TOGGLE_DEFAULT));

        let req_decl = PayloadDeclaration::new(
            PayloadId(REQ_CHANNEL.to_owned()),
            PROTOCOL_VERSION.to_owned(),
            PayloadProtocol::Play,
            PayloadDirection::ToServer,
            false,
            HandlerThread::Main,
        );
        registrar.add_payload(req_decl, Some(Arc::new(RequestHandler)), None);

        let resp_decl = PayloadDeclaration::new(
            PayloadId(RESP_CHANNEL.to_owned()),
            PROTOCOL_VERSION.to_owned(),
            PayloadProtocol::Play,
            PayloadDirection::ToClient,
            false,
            HandlerThread::Main,
        );
        registrar.add_payload(resp_decl, None, Some(Arc::new(ResponseHandler)));
    }

    fn register_gui_layers(&self, _cx: &RegistrationContext, event: &mut RegisterGuiLayersEvent<'_>) {
        event.layers.push(GuiLayer {
            id: LAYER_ID.to_owned(),
            placement: GuiLayerPlacement::AboveAll,
        });
    }

    fn input_key(&self, host: &mut dyn ClientHost, event: &mut InputKeyEvent<'_>) {
        if event.key == "key.keyboard.left.shift" || event.key == "key.keyboard.right.shift" {
            if let Ok(mut st) = client_state().lock() {
                st.shift_down = event.action != KeyAction::Release;
            }
            return;
        }
        if event.action == KeyAction::Press
            && event.key == KEY_TOGGLE_DEFAULT
            && host.current_screen().is_none()
        {
            let next = if let Ok(mut st) = client_state().lock() {
                st.toggled_hidden = !st.toggled_hidden;
                !st.toggled_hidden
            } else {
                true
            };
            host.set_setting(
                "open_waila",
                KEY_ENABLED,
                if next { "true" } else { "false" },
            );
        }
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        if !host.on("open_waila") || host.current_screen().is_some() {
            return;
        }
        let cfg = read_config(host);
        if !cfg.enabled {
            return;
        }
        let Some(target) = host.crosshair_target() else {
            return;
        };
        let CrosshairTarget::Block { pos, hit, .. } = target else {
            return;
        };
        let bp = [pos.x, pos.y, pos.z];
        let face_dir = match hit.face {
            [0, -1, 0] => Some(mod_api::Direction::Down),
            [0, 1, 0] => Some(mod_api::Direction::Up),
            [0, 0, -1] => Some(mod_api::Direction::North),
            [0, 0, 1] => Some(mod_api::Direction::South),
            [-1, 0, 0] => Some(mod_api::Direction::West),
            [1, 0, 0] => Some(mod_api::Direction::East),
            _ => None,
        };
        let face = code_from_face(face_dir);

        let should_send = if let Ok(mut st) = client_state().lock() {
            st.tick_counter = st.tick_counter.wrapping_add(1);
            let moved = st.last_requested_pos != Some(bp) || st.last_requested_face != face;
            let elapsed = st.tick_counter.wrapping_sub(st.last_requested_tick);
            if moved || elapsed >= REQUEST_INTERVAL_TICKS {
                st.last_requested_pos = Some(bp);
                st.last_requested_face = face;
                st.last_requested_tick = st.tick_counter;
                true
            } else {
                false
            }
        } else {
            false
        };

        if should_send {
            let req = InspectRequest {
                pos: bp,
                face,
                include_details: true,
            };
            let _ = host.send_payload_to_server(
                &PayloadId(REQ_CHANNEL.to_owned()),
                PayloadBytes(req.encode()),
            );
        }
    }

    fn gui_layer_draw(&self, host: &dyn ClientHost, event: &mut GuiLayerDrawEvent<'_>) {
        if event.layer != LAYER_ID {
            return;
        }
        if !host.on("open_waila")
            || host.hud_mode() != HudMode::AllVisible
            || host.debug_overlay_visible()
            || host.current_screen().is_some()
        {
            return;
        }
        let cfg = read_config(host);
        if !cfg.enabled {
            return;
        }

        let Some(target) = host.crosshair_target() else {
            return;
        };
        let (shift_down, cached_resp) = if let Ok(st) = client_state().lock() {
            (st.shift_down, st.cached_resp.clone())
        } else {
            (false, None)
        };
        let show_details = !cfg.shift_for_details || shift_down;

        match target {
            CrosshairTarget::Block { pos, state, .. } => {
                let bp = [pos.x, pos.y, pos.z];
                if let Some(cam) = host.camera() {
                    let dx = f64::from(bp[0]) + 0.5 - cam.position[0];
                    let dy = f64::from(bp[1]) + 0.5 - cam.position[1];
                    let dz = f64::from(bp[2]) + 0.5 - cam.position[2];
                    if dx * dx + dy * dy + dz * dz > MAX_LOCAL_RANGE_SQ {
                        return;
                    }
                }
                let card = build_block_card(
                    host,
                    bp,
                    state,
                    cached_resp.as_ref().filter(|r| r.pos == bp),
                    &cfg,
                    show_details,
                );
                draw_tooltip(event.draw, host, &card, &cfg);
            }
            CrosshairTarget::Entity { entity, .. } => {
                let Some(card) = build_entity_card(host, entity, &cfg, show_details) else {
                    return;
                };
                draw_tooltip(event.draw, host, &card, &cfg);
            }
            _ => {}
        }
    }
}

fn build_block_card(
    host: &dyn ClientHost,
    pos: [i32; 3],
    state: mod_api::BlockState,
    resp: Option<&InspectResponse>,
    cfg: &WailaConfig,
    show_details: bool,
) -> TooltipCard {
    let block_id = state.block().id(host);
    let (ns, _) = split_id(&block_id);
    let mods = host.mods();
    let mod_name = mods.display_name(ns).to_owned();

    let title = resp
        .and_then(|r| r.title_override.clone().or_else(|| r.custom_name.clone()))
        .unwrap_or_else(|| humanize_id(&block_id));

    let harvest_line = if cfg.show_harvest {
        guess_harvest_info(&block_id).map(|(tool, tier)| {
            let held = host
                .local_player()
                .and_then(|p| host.client_living_snapshot(p.entity()))
                .and_then(|snap| snap.equipment)
                .and_then(|eq| eq[0].clone())
                .map(|s| s.item().id(host));
            let ok = can_harvest_with(held.as_deref(), tool, tier);
            let label = if tier.is_empty() {
                tool.to_owned()
            } else {
                format!("{tool} ({tier})")
            };
            (ok, label)
        })
    } else {
        None
    };

    let breaking_progress = host.local_player().and_then(|p| {
        match p.block_breaking(host) {
            Some(BlockBreakingState::Breaking {
                position, progress, ..
            }) if position.x == pos[0] && position.y == pos[1] && position.z == pos[2] => {
                Some(progress)
            }
            _ => None,
        }
    });

    let mut lines = Vec::new();
    let mut detail_lines = Vec::new();

    if cfg.show_block_state {
        collect_block_state_lines(host, &block_id, pos, &mut lines, &mut detail_lines);
    }
    if let Some(r) = resp {
        lines.extend(r.lines.iter().cloned());
        detail_lines.extend(r.detail_lines.iter().cloned());
    }

    let icon_fluid_id = resp
        .and_then(|r| r.fluids.first())
        .map(|f| f.fluid_id.clone());

    TooltipCard {
        icon_item_id: Some(block_id.clone()),
        icon_fluid_id,
        title,
        mod_name,
        registry_id: block_id,
        coords: Some(pos),
        harvest_line,
        breaking_progress,
        locked: resp.is_some_and(|r| r.locked),
        lines,
        detail_lines,
        bars: resp.map_or_else(Vec::new, |r| r.bars.clone()),
        energy: resp.and_then(|r| r.energy.clone()),
        fluids: resp.map_or_else(Vec::new, |r| r.fluids.clone()),
        items: resp.map_or_else(Vec::new, |r| r.items.clone()),
        health: None,
        show_details,
    }
}

fn collect_block_state_lines(
    host: &dyn ClientHost,
    block_id: &str,
    pos: [i32; 3],
    lines: &mut Vec<String>,
    detail_lines: &mut Vec<String>,
) {
    let Some(level) = host.client_session().client_level() else {
        return;
    };
    let prop = |name: &str| level.block_property(host, pos, name);

    if let Some(age_str) = prop("age")
        && let Ok(age) = age_str.parse::<u32>()
    {
        let max_age = if block_id.ends_with("beetroots")
            || block_id.ends_with("nether_wart")
            || block_id.ends_with("sweet_berry_bush")
        {
            3
        } else if block_id.ends_with("wheat")
            || block_id.ends_with("carrots")
            || block_id.ends_with("potatoes")
        {
            7
        } else {
            0
        };
        if let Some(pct) = (age * 100).checked_div(max_age) {
            let pct = pct.min(100);
            if age >= max_age {
                lines.push("Growth: 100% (Mature)".to_owned());
            } else {
                lines.push(format!("Growth: {pct}%"));
            }
        }
    }

    if let Some(power) = prop("power")
        && let Ok(p) = power.parse::<u32>()
        && (p > 0 || block_id.ends_with("redstone_wire"))
    {
        lines.push(format!("Power: {p}"));
    }

    if block_id.ends_with("repeater") {
        if let Some(delay) = prop("delay") {
            lines.push(format!("Delay: {delay} tick(s)"));
        }
        if prop("locked").as_deref() == Some("true") {
            lines.push("Locked".to_owned());
        }
    }

    if block_id.ends_with("comparator")
        && let Some(mode) = prop("mode")
    {
        lines.push(format!("Mode: {}", humanize_id(&mode)));
    }

    if let Some(honey) = prop("honey_level")
        && (block_id.ends_with("beehive") || block_id.ends_with("bee_nest"))
    {
        lines.push(format!("Honey: {honey}/5"));
    }

    if block_id.ends_with("composter")
        && let Some(level) = prop("level")
    {
        lines.push(format!("Fill: {level}/8"));
    }

    if block_id.contains("cauldron")
        && let Some(level) = prop("level")
    {
        lines.push(format!("Level: {level}/3"));
    }

    if block_id.ends_with("farmland")
        && let Some(moisture) = prop("moisture")
    {
        lines.push(format!("Moisture: {moisture}/7"));
    }

    if block_id.ends_with("cake")
        && let Some(bites) = prop("bites")
        && let Ok(b) = bites.parse::<u32>()
    {
        lines.push(format!("Slices: {}/7", 7u32.saturating_sub(b)));
    }

    if block_id.ends_with("note_block")
        && let Some(note) = prop("note")
        && let Ok(n) = note.parse::<u32>()
    {
        lines.push(format!("Note: {} ({n})", note_name(n)));
        if let Some(inst) = prop("instrument") {
            detail_lines.push(format!("Instrument: {}", humanize_id(&inst)));
        }
    }
}

fn build_entity_card(
    host: &dyn ClientHost,
    entity: mod_api::EntityRef,
    cfg: &WailaConfig,
    show_details: bool,
) -> Option<TooltipCard> {
    let snap = host.client_living_snapshot(entity)?;
    let kind_id = snap
        .kind
        .map(|k| k.id(host))
        .unwrap_or_else(|| "minecraft:entity".to_owned());
    let (ns, _) = split_id(&kind_id);
    let mods = host.mods();
    let mod_name = mods.display_name(ns).to_owned();

    let mut lines = Vec::new();
    let mut detail_lines = Vec::new();

    if cfg.show_entity_details {
        if snap.baby == Some(true) {
            lines.push("Baby".to_owned());
        }
        if snap.tamed == Some(true) {
            let state = if snap.sitting == Some(true) {
                "Tamed · Sitting"
            } else {
                "Tamed"
            };
            lines.push(state.to_owned());
        }
        if let Some(ref effects) = snap.effects
            && !effects.is_empty()
        {
            lines.push(format!("Effects: {}", effects.len()));
            for eff in effects.iter().take(4) {
                detail_lines.push(format!(
                    "{} ({}s)",
                    humanize_id(&eff.id.id(host)),
                    eff.duration / 20
                ));
            }
        }
        if let Some(ref eq) = snap.equipment {
            let worn = eq.iter().filter(|s| s.is_some()).count();
            if worn > 0 {
                detail_lines.push(format!("Equipment: {worn} slot(s)"));
            }
        }
    }

    let health = match (snap.health, snap.max_health) {
        (Some(cur), Some(max)) if max > 0.0 => Some((cur, max, snap.absorption.unwrap_or(0.0))),
        _ => None,
    };

    Some(TooltipCard {
        icon_item_id: None,
        icon_fluid_id: None,
        title: humanize_id(&kind_id),
        mod_name,
        registry_id: kind_id,
        coords: None,
        harvest_line: None,
        breaking_progress: None,
        locked: false,
        lines,
        detail_lines,
        bars: Vec::new(),
        energy: None,
        fluids: Vec::new(),
        items: Vec::new(),
        health,
        show_details,
    })
}
