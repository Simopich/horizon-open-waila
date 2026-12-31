# Open WAILA Plugin API (`open_waila` NBT Contract)

Because Horizon `26.4.1` runs code mods inside isolated WebAssembly sandboxes, mods cannot call each other's Rust functions directly. **Open WAILA** uses a **zero-coupling, server-side NBT convention** that works immediately across all mods with:

- **Zero compile-time or runtime dependencies** on `open_waila`.
- **Zero payload load-order races** or cross-mod registration coupling.
- **Zero runtime overhead** when no player is looking at your block.
- Full compatibility with both single-player and dedicated multiplayer servers (requests are throttled every 4 client ticks, clamped to 24 blocks, restricted to loaded chunks, and respect container locks).

## How to Publish Custom Tooltip Data

Inside your block entity's NBT compound (`BlockEntity.saveWithoutMetadata`), write an optional child compound named **`open_waila`**.

```nbt
open_waila: {
  title: "Infested Leaves",         // Optional string: overrides display title
  lines: [                          // Optional list of strings (max 8 shown)
    "Progress: 68%",
    "Output: String"
  ],
  detail_lines: [                   // Optional list of strings (max 8, shown when holding Shift)
    "Spreading radius: 1 block"
  ],
  bar: {                            // Optional single progress/status bar
    label: "Infesting",             // String label
    value: 68,                      // Numeric (Byte/Short/Int/Long/Float/Double)
    max: 100,                       // Numeric (> 0)
    color: "#4CAF50"                // Optional "#RRGGBB" or "#AARRGGBB" (default: "#4CAF50")
  },
  bars: [                           // Optional list of bars (max 4 total including `bar`)
    { label: "Heat", value: 420, max: 1000, color: "#FF7043" }
  ],
  hide_contents: 1b,                // Optional byte/bool: hide default container item summary
  hide_default: 1b                  // Optional byte/bool: hide automatic capability summaries
}
```

## Field Reference

| Field | Type | Required | Notes |
| --- | --- | --- | --- |
| `title` | `String` | No | Overrides the block's display name in the tooltip header. |
| `lines` | `List<String>` | No | Body lines shown whenever the block is targeted. Truncated at 8 lines. |
| `detail_lines` | `List<String>` | No | Additional lines shown only while holding **Shift** (or always if Shift-for-details is disabled). Truncated at 8 lines. |
| `bar` | `Compound` | No | Single progress/resource bar with `label`, `value`, `max`, and optional `color`. |
| `bars` | `List<Compound>` | No | Additional bars using the same schema. Total bars capped at 4. |
| `hide_contents` | `Byte` (0/1) | No | When non-zero, suppresses the vanilla/mod container item preview. |
| `hide_default` | `Byte` (0/1) | No | When non-zero, suppresses automatic `ENERGY` / `FLUIDS` / `ITEMS` capability rows. |

## Color Format

`bar.color` accepts `#RRGGBB` (implicit alpha `0xFF`) or `#AARRGGBB`. Invalid strings fall back to Open WAILA's default green accent (`#4CAF50`).

## Built-In Adapters (First-Party Horizon Mods)

Open WAILA also inspects existing first-party block-entity NBT keys automatically so current mods display rich tooltips without needing immediate changes:

- **`exdeorum`**: Barrel (`ex_fluid`, `ex_fluid_amt`, `ex_compost`, `ex_progress`, `ex_output`), Crucible (`ex_solids`, `ex_fluid_amt`, `ex_solid_block`), Sieve (`ex_mesh`, `ex_contents`, `ex_progress`), Machines (`energy`, `ex_progress`), and Bites (`ex_bites`).
- **`cobblegen`**: Cobblestone Generator (`cg_stored`).
- **`mob_grinding_utils`**: XP Tank/Drain/Hopper/Fan/Spikes (`mgu_xp`, `mgu_kills`, `mgu_open`, `mgu_stored_items`, `mgu_facing`).
- **`botanypots`**: Botany Pot (`bp_soil`, `bp_crop`, `bp_growth`, `bp_required`, `bp_valid`).
- **`hostile_neural_networks`**: Simulation Chamber & Loot Fabricator (`hnn_progress`, `hnn_sel`).
- **`drawers`**: Storage Drawers (`sd_item`, `sd_count`, `sd_locked`, `sd_void`, `sd_void_installed`, `sd_upgrades`).
- **`trashcans`**: Trash Cans (`tc_voided_items`, `tc_voided_energy`, `energy`).
- **`compact_machines`**: Compact Machines & Tunnels (`cm_room_id`, `cm_tier`, `cm_size`, `cm_face`, `cm_mode`, `cm_ext_dim`).
- **`lootbags`**: Loot Bag Opener & Recycler (`lb_points`, `lb_selected`, `lb_fill`).
- **`chance_cubes`**: Chance Cube (`cc_chance`).

If a block entity exposes both the standard `open_waila` compound **and** legacy keys, `open_waila` takes priority.
