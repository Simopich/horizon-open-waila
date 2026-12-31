//! Compact, panic-free binary wire protocol for client <-> server target inspection.

pub const REQ_CHANNEL: &str = "open_waila:req";
pub const RESP_CHANNEL: &str = "open_waila:resp";
pub const PROTOCOL_VERSION: &str = "1";

const MAX_STR_LEN: usize = 256;
const MAX_LINES: usize = 16;
const MAX_BARS: usize = 6;
const MAX_ITEMS: usize = 36;
const MAX_FLUIDS: usize = 6;

/// Client -> server request asking for rich inspection of a block position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InspectRequest {
    pub pos: [i32; 3],
    /// Face code: 0=Down, 1=Up, 2=North, 3=South, 4=West, 5=East, 255=None.
    pub face: u8,
    pub include_details: bool,
}

impl InspectRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(14);
        out.extend_from_slice(&self.pos[0].to_le_bytes());
        out.extend_from_slice(&self.pos[1].to_le_bytes());
        out.extend_from_slice(&self.pos[2].to_le_bytes());
        out.push(self.face);
        out.push(u8::from(self.include_details));
        out
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != 14 {
            return None;
        }
        let x = i32::from_le_bytes(bytes[0..4].try_into().ok()?);
        let y = i32::from_le_bytes(bytes[4..8].try_into().ok()?);
        let z = i32::from_le_bytes(bytes[8..12].try_into().ok()?);
        Some(Self {
            pos: [x, y, z],
            face: bytes[12],
            include_details: bytes[13] != 0,
        })
    }
}

/// Progress or resource bar displayed inside the tooltip card.
#[derive(Clone, Debug, PartialEq)]
pub struct BarInfo {
    pub label: String,
    pub value: f64,
    pub max: f64,
    pub color: u32,
}

/// Merged item stack summary entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemSummary {
    pub item_id: String,
    pub count: u32,
}

/// Fluid tank entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FluidInfo {
    pub fluid_id: String,
    pub amount: u64,
    pub capacity: u64,
}

/// Energy capability snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnergyInfo {
    pub stored: u64,
    pub capacity: u64,
    pub face: u8,
}

/// Server -> client inspection response for a block position.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InspectResponse {
    pub pos: [i32; 3],
    pub title_override: Option<String>,
    pub custom_name: Option<String>,
    pub locked: bool,
    pub lines: Vec<String>,
    pub detail_lines: Vec<String>,
    pub bars: Vec<BarInfo>,
    pub energy: Option<EnergyInfo>,
    pub fluids: Vec<FluidInfo>,
    pub items: Vec<ItemSummary>,
    pub total_slots: u16,
    pub used_slots: u16,
}

impl InspectResponse {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(128);
        out.extend_from_slice(&self.pos[0].to_le_bytes());
        out.extend_from_slice(&self.pos[1].to_le_bytes());
        out.extend_from_slice(&self.pos[2].to_le_bytes());
        write_opt_str(&mut out, self.title_override.as_deref());
        write_opt_str(&mut out, self.custom_name.as_deref());
        out.push(u8::from(self.locked));

        let lines_len = self.lines.len().min(MAX_LINES);
        out.push(lines_len as u8);
        for line in &self.lines[..lines_len] {
            write_str(&mut out, line);
        }

        let details_len = self.detail_lines.len().min(MAX_LINES);
        out.push(details_len as u8);
        for line in &self.detail_lines[..details_len] {
            write_str(&mut out, line);
        }

        let bars_len = self.bars.len().min(MAX_BARS);
        out.push(bars_len as u8);
        for bar in &self.bars[..bars_len] {
            write_str(&mut out, &bar.label);
            out.extend_from_slice(&bar.value.to_le_bytes());
            out.extend_from_slice(&bar.max.to_le_bytes());
            out.extend_from_slice(&bar.color.to_le_bytes());
        }

        match &self.energy {
            Some(e) => {
                out.push(1);
                out.extend_from_slice(&e.stored.to_le_bytes());
                out.extend_from_slice(&e.capacity.to_le_bytes());
                out.push(e.face);
            }
            None => out.push(0),
        }

        let fluids_len = self.fluids.len().min(MAX_FLUIDS);
        out.push(fluids_len as u8);
        for fluid in &self.fluids[..fluids_len] {
            write_str(&mut out, &fluid.fluid_id);
            out.extend_from_slice(&fluid.amount.to_le_bytes());
            out.extend_from_slice(&fluid.capacity.to_le_bytes());
        }

        let items_len = self.items.len().min(MAX_ITEMS);
        out.push(items_len as u8);
        for item in &self.items[..items_len] {
            write_str(&mut out, &item.item_id);
            out.extend_from_slice(&item.count.to_le_bytes());
        }

        out.extend_from_slice(&self.total_slots.to_le_bytes());
        out.extend_from_slice(&self.used_slots.to_le_bytes());
        out
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut r = Reader { bytes, pos: 0 };
        let x = r.read_i32()?;
        let y = r.read_i32()?;
        let z = r.read_i32()?;
        let title_override = r.read_opt_str()?;
        let custom_name = r.read_opt_str()?;
        let locked = r.read_u8()? != 0;

        let lines_len = (r.read_u8()? as usize).min(MAX_LINES);
        let mut lines = Vec::with_capacity(lines_len);
        for _ in 0..lines_len {
            lines.push(r.read_str()?);
        }

        let details_len = (r.read_u8()? as usize).min(MAX_LINES);
        let mut detail_lines = Vec::with_capacity(details_len);
        for _ in 0..details_len {
            detail_lines.push(r.read_str()?);
        }

        let bars_len = (r.read_u8()? as usize).min(MAX_BARS);
        let mut bars = Vec::with_capacity(bars_len);
        for _ in 0..bars_len {
            let label = r.read_str()?;
            let value = r.read_f64()?;
            let max = r.read_f64()?;
            let color = r.read_u32()?;
            bars.push(BarInfo {
                label,
                value,
                max,
                color,
            });
        }

        let energy = if r.read_u8()? != 0 {
            Some(EnergyInfo {
                stored: r.read_u64()?,
                capacity: r.read_u64()?,
                face: r.read_u8()?,
            })
        } else {
            None
        };

        let fluids_len = (r.read_u8()? as usize).min(MAX_FLUIDS);
        let mut fluids = Vec::with_capacity(fluids_len);
        for _ in 0..fluids_len {
            fluids.push(FluidInfo {
                fluid_id: r.read_str()?,
                amount: r.read_u64()?,
                capacity: r.read_u64()?,
            });
        }

        let items_len = (r.read_u8()? as usize).min(MAX_ITEMS);
        let mut items = Vec::with_capacity(items_len);
        for _ in 0..items_len {
            items.push(ItemSummary {
                item_id: r.read_str()?,
                count: r.read_u32()?,
            });
        }

        let total_slots = r.read_u16()?;
        let used_slots = r.read_u16()?;

        Some(Self {
            pos: [x, y, z],
            title_override,
            custom_name,
            locked,
            lines,
            detail_lines,
            bars,
            energy,
            fluids,
            items,
            total_slots,
            used_slots,
        })
    }
}

pub fn face_from_code(code: u8) -> Option<mod_api::Direction> {
    match code {
        0 => Some(mod_api::Direction::Down),
        1 => Some(mod_api::Direction::Up),
        2 => Some(mod_api::Direction::North),
        3 => Some(mod_api::Direction::South),
        4 => Some(mod_api::Direction::West),
        5 => Some(mod_api::Direction::East),
        _ => None,
    }
}

pub fn code_from_face(face: Option<mod_api::Direction>) -> u8 {
    match face {
        Some(mod_api::Direction::Down) => 0,
        Some(mod_api::Direction::Up) => 1,
        Some(mod_api::Direction::North) => 2,
        Some(mod_api::Direction::South) => 3,
        Some(mod_api::Direction::West) => 4,
        Some(mod_api::Direction::East) => 5,
        None => 255,
    }
}

pub fn face_code_name(code: u8) -> &'static str {
    match code {
        0 => "Down",
        1 => "Up",
        2 => "North",
        3 => "South",
        4 => "West",
        5 => "East",
        _ => "",
    }
}

fn write_str(out: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    let len = bytes.len().min(MAX_STR_LEN);
    out.extend_from_slice(&(len as u16).to_le_bytes());
    out.extend_from_slice(&bytes[..len]);
}

fn write_opt_str(out: &mut Vec<u8>, s: Option<&str>) {
    match s {
        Some(val) => {
            out.push(1);
            write_str(out, val);
        }
        None => out.push(0),
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        let slice = self.bytes.get(self.pos..end)?;
        self.pos = end;
        Some(slice)
    }
    fn read_u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn read_u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn read_u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn read_i32(&mut self) -> Option<i32> {
        Some(i32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn read_u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    fn read_f64(&mut self) -> Option<f64> {
        Some(f64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    fn read_str(&mut self) -> Option<String> {
        let len = (self.read_u16()? as usize).min(MAX_STR_LEN);
        let slice = self.take(len)?;
        Some(String::from_utf8_lossy(slice).into_owned())
    }
    fn read_opt_str(&mut self) -> Option<Option<String>> {
        if self.read_u8()? != 0 {
            Some(Some(self.read_str()?))
        } else {
            Some(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_round_trip() {
        let req = InspectRequest {
            pos: [12, 64, -30],
            face: 1,
            include_details: true,
        };
        let encoded = req.encode();
        assert_eq!(InspectRequest::decode(&encoded), Some(req));
        assert_eq!(InspectRequest::decode(&[0, 1, 2]), None);
    }

    #[test]
    fn response_round_trip() {
        let resp = InspectResponse {
            pos: [5, 70, 9],
            title_override: Some("Infested Leaves".to_owned()),
            custom_name: None,
            locked: false,
            lines: vec!["Progress: 68%".to_owned()],
            detail_lines: vec!["Spreading radius: 1".to_owned()],
            bars: vec![BarInfo {
                label: "Infesting".to_owned(),
                value: 68.0,
                max: 100.0,
                color: 0xFF4C_AF50,
            }],
            energy: Some(EnergyInfo {
                stored: 12_500,
                capacity: 100_000,
                face: 1,
            }),
            fluids: vec![FluidInfo {
                fluid_id: "minecraft:water".to_owned(),
                amount: 1_000,
                capacity: 8_000,
            }],
            items: vec![ItemSummary {
                item_id: "minecraft:cobblestone".to_owned(),
                count: 64,
            }],
            total_slots: 27,
            used_slots: 1,
        };
        let encoded = resp.encode();
        assert_eq!(InspectResponse::decode(&encoded), Some(resp));
    }
}
