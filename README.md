# Open WAILA

A clean-room, open-source (**MIT**) WAILA / Jade-style HUD inspector for **Horizon `26.4.1`**, written in pure WebAssembly `horizon-mod-api` with 100% original code and pixel-art icon.

## Features

- **Clean HUD overlay** (`open_waila:tooltip` GUI layer) positioned at **Top Center**, **Top Left**, or **Top Right**.
  - Dark translucent card with subtle border and accent bar.
  - Real `16×16` item/block icon (or fluid swatch for fluid tanks).
  - Display name, originating mod name in blue italics (via `host.mods().display_name`), and optional registry ID / coordinates.
  - Automatically hidden when `F1`, `F3`, or any screen/menu is open.
- **Vanilla & modded block inspection** (throttled server request every 4 client ticks, max range 24 blocks, loaded chunks only, locked containers hide contents):
  - Harvestability indicator (`✓` / `✗`) with required tool & tier, plus live mining progress bar.
  - Block states: crop growth %, redstone power, repeater delay/lock, comparator mode, beehive honey/bees, composter level, cauldron level, farmland moisture, cake slices, spawner mob, jukebox disc, note block note, lectern page.
  - Containers (`chest`, `barrel`, `hopper`, `shulker_box`, `dispenser`, `dropper`, etc.): merged item icons + counts, hold **Shift** to expand the full list.
  - Furnaces, smokers, blast furnaces & brewing stands: cook/brew progress & fuel level.
  - Generic Horizon capabilities: **`ENERGY`** (`12.5k / 100k FE` + face), **`FLUIDS`** (fluid name + mB bar), and **`ITEMS`** (slot summary).
- **Entity inspection**:
  - Health bar / hearts, absorption, active effects, baby/adult, tamed/sitting state, equipment count, villager profession & level, horse/llama stats, and Shift details.
- **Zero-coupling cross-mod Plugin API** — see [PLUGIN_API.md](PLUGIN_API.md):
  - Any mod can attach an optional `"open_waila"` compound tag inside its block entity NBT.
  - Includes built-in read-only adapters for `exdeorum`, `cobblegen`, `mob_grinding_utils`, `botanypots`, `hostile_neural_networks`, `drawers`, `trashcans`, `compact_machines`, `lootbags`, and `chance_cubes`.
- **Configurable** in `Options > Mods > Open WAILA > Config`:
  - Enabled toggle (default `true`) + toggle key (`K` by default).
  - Position (`top_center`, `top_left`, `top_right`), scale, opacity.
  - Shift-for-details mode.
  - Individual toggles for mod name, harvest tool, block state, contents, energy, fluids, entity details, coordinates, and registry ID (off by default).

## Build & Verify

```bash
cargo test
cargo clippy --all-targets -- -D warnings
CARGO_BUILD_JOBS=1 CARGO_PROFILE_HORIZON_WASM_OPT_LEVEL=2 cargo horizon-mod build --wasm
cargo horizon-mod check
```

## License

MIT — see [LICENSE](LICENSE).
