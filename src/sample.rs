use hound::WavReader;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct SampleBuffer {
    /// Interleaved stereo f32 samples: [L0, R0, L1, R1, ...]
    pub data: Vec<f32>,
    pub sample_rate: u32,
    pub frames: usize,
}

impl SampleBuffer {
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let mut reader = WavReader::open(path.as_ref())
            .map_err(|e| format!("Failed to open WAV {}: {}", path.as_ref().display(), e))?;
        let spec = reader.spec();
        let channels = spec.channels as usize;
        let sample_rate = spec.sample_rate;

        let raw_samples: Vec<f32> = match spec.sample_format {
            hound::SampleFormat::Float => reader
                .samples::<f32>()
                .filter_map(Result::ok)
                .collect(),
            hound::SampleFormat::Int => {
                let max_val = (1i64 << (spec.bits_per_sample - 1)) as f32;
                reader
                    .samples::<i32>()
                    .filter_map(Result::ok)
                    .map(|s| s as f32 / max_val)
                    .collect()
            }
        };

        if raw_samples.is_empty() {
            return Err("Empty sample audio".to_string());
        }

        // Convert to interleaved stereo
        let data = match channels {
            1 => {
                let mut stereo = Vec::with_capacity(raw_samples.len() * 2);
                for s in raw_samples {
                    stereo.push(s);
                    stereo.push(s);
                }
                stereo
            }
            2 => raw_samples,
            _ => {
                // Mix down to stereo if more than 2 channels
                let frames = raw_samples.len() / channels;
                let mut stereo = Vec::with_capacity(frames * 2);
                for i in 0..frames {
                    let left = raw_samples[i * channels];
                    let right = raw_samples[i * channels + 1];
                    stereo.push(left);
                    stereo.push(right);
                }
                stereo
            }
        };

        let frames = data.len() / 2;
        Ok(Self {
            data,
            sample_rate,
            frames,
        })
    }
}

pub struct SampleBank {
    pub samples: Vec<SampleBuffer>,
    path_to_id: HashMap<PathBuf, usize>,
}

impl SampleBank {
    pub fn new() -> Self {
        Self {
            samples: Vec::new(),
            path_to_id: HashMap::new(),
        }
    }

    pub fn get_or_load<P: AsRef<Path>>(&mut self, path: P) -> Result<usize, String> {
        let canon = path.as_ref().to_path_buf();
        if let Some(&id) = self.path_to_id.get(&canon) {
            return Ok(id);
        }

        let buffer = SampleBuffer::load(&canon)?;
        let id = self.samples.len();
        self.samples.push(buffer);
        self.path_to_id.insert(canon, id);
        Ok(id)
    }

    pub fn get(&self, id: usize) -> Option<&SampleBuffer> {
        self.samples.get(id)
    }
}
