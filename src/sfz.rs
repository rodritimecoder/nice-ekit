use crate::sample::SampleBank;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct SfzRegion {
    pub sample_path: PathBuf,
    pub sample_id: usize,
    pub lokey: u8,
    pub hikey: u8,
    pub lovel: u8,
    pub hivel: u8,
    pub group: Option<u32>,
    pub off_by: Option<u32>,
    pub volume_db: f32,
    pub pan: f32,
    pub seq_length: u32,
    pub seq_position: u32,
    pub ampeg_release: f32,
}

impl Default for SfzRegion {
    fn default() -> Self {
        Self {
            sample_path: PathBuf::new(),
            sample_id: 0,
            lokey: 0,
            hikey: 127,
            lovel: 0,
            hivel: 127,
            group: None,
            off_by: None,
            volume_db: 0.0,
            pan: 0.0,
            seq_length: 1,
            seq_position: 1,
            ampeg_release: 0.2,
        }
    }
}

pub struct SfzInstrument {
    pub regions: Vec<SfzRegion>,
    /// Round-robin step index keyed by (midi_note, velocity_bracket)
    pub rr_counters: HashMap<u8, usize>,
}

impl SfzInstrument {
    pub fn new() -> Self {
        Self {
            regions: Vec::new(),
            rr_counters: HashMap::new(),
        }
    }

    pub fn load<P: AsRef<Path>>(sfz_path: P, bank: &mut SampleBank) -> Result<Self, String> {
        let sfz_file = sfz_path.as_ref();
        let base_dir = sfz_file.parent().unwrap_or_else(|| Path::new("."));
        let content = fs::read_to_string(sfz_file)
            .map_err(|e| format!("Failed to read SFZ {}: {}", sfz_file.display(), e))?;

        let mut instrument = Self::new();
        let mut default_group = SfzRegion::default();
        let mut current_region = SfzRegion::default();
        let mut in_region = false;

        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with("//") {
                continue;
            }

            // Simple SFZ header parser
            let mut remaining = line;
            while !remaining.is_empty() {
                if remaining.starts_with("<group>") {
                    if in_region && !current_region.sample_path.as_os_str().is_empty() {
                        if let Ok(id) = bank.get_or_load(&current_region.sample_path) {
                            current_region.sample_id = id;
                            instrument.regions.push(current_region.clone());
                        }
                    }
                    default_group = SfzRegion::default();
                    current_region = default_group.clone();
                    in_region = false;
                    remaining = remaining[7..].trim_start();
                } else if remaining.starts_with("<region>") {
                    if in_region && !current_region.sample_path.as_os_str().is_empty() {
                        if let Ok(id) = bank.get_or_load(&current_region.sample_path) {
                            current_region.sample_id = id;
                            instrument.regions.push(current_region.clone());
                        }
                    }
                    current_region = default_group.clone();
                    in_region = true;
                    remaining = remaining[8..].trim_start();
                } else if remaining.starts_with("<global>") || remaining.starts_with("<master>") {
                    remaining = remaining[8..].trim_start();
                } else {
                    // Parse key=value opcode
                    if let Some(eq_idx) = remaining.find('=') {
                        let key = remaining[..eq_idx].trim();
                        let rest = remaining[eq_idx + 1..].trim_start();
                        let end_idx = rest.find(' ').unwrap_or(rest.len());
                        let val = rest[..end_idx].trim();

                        Self::parse_opcode(
                            key,
                            val,
                            base_dir,
                            if in_region { &mut current_region } else { &mut default_group },
                        );

                        remaining = rest[end_idx..].trim_start();
                    } else {
                        break;
                    }
                }
            }
        }

        if in_region && !current_region.sample_path.as_os_str().is_empty() {
            if let Ok(id) = bank.get_or_load(&current_region.sample_path) {
                current_region.sample_id = id;
                instrument.regions.push(current_region);
            }
        }

        Ok(instrument)
    }

    fn parse_opcode(key: &str, val: &str, base_dir: &Path, region: &mut SfzRegion) {
        match key {
            "sample" => {
                let clean_val = val.replace('\\', "/");
                region.sample_path = base_dir.join(clean_val);
            }
            "key" => {
                if let Ok(k) = val.parse::<u8>() {
                    region.lokey = k;
                    region.hikey = k;
                }
            }
            "lokey" => {
                if let Ok(k) = val.parse::<u8>() {
                    region.lokey = k;
                }
            }
            "hikey" => {
                if let Ok(k) = val.parse::<u8>() {
                    region.hikey = k;
                }
            }
            "lovel" => {
                if let Ok(v) = val.parse::<u8>() {
                    region.lovel = v;
                }
            }
            "hivel" => {
                if let Ok(v) = val.parse::<u8>() {
                    region.hivel = v;
                }
            }
            "group" => {
                if let Ok(g) = val.parse::<u32>() {
                    region.group = Some(g);
                }
            }
            "off_by" => {
                if let Ok(ob) = val.parse::<u32>() {
                    region.off_by = Some(ob);
                }
            }
            "volume" => {
                if let Ok(vol) = val.parse::<f32>() {
                    region.volume_db = vol;
                }
            }
            "pan" => {
                if let Ok(p) = val.parse::<f32>() {
                    region.pan = p / 100.0;
                }
            }
            "seq_length" => {
                if let Ok(sl) = val.parse::<u32>() {
                    region.seq_length = sl;
                }
            }
            "seq_position" => {
                if let Ok(sp) = val.parse::<u32>() {
                    region.seq_position = sp;
                }
            }
            "ampeg_release" => {
                if let Ok(rel) = val.parse::<f32>() {
                    region.ampeg_release = rel;
                }
            }
            _ => {}
        }
    }

    /// Selects the matching multi-velocity round-robin region for a given strike
    pub fn trigger(&mut self, note: u8, velocity: u8) -> Option<&SfzRegion> {
        let matching_indices: Vec<usize> = self
            .regions
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                note >= r.lokey
                    && note <= r.hikey
                    && velocity >= r.lovel
                    && velocity <= r.hivel
            })
            .map(|(idx, _)| idx)
            .collect();

        if matching_indices.is_empty() {
            return None;
        }

        let count = matching_indices.len();
        let counter = self.rr_counters.entry(note).or_insert(0);
        let chosen_idx = matching_indices[*counter % count];
        *counter = (*counter + 1) % 1024;

        Some(&self.regions[chosen_idx])
    }
}
