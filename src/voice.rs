use crate::sample::SampleBuffer;

#[derive(Clone, Copy, Debug)]
pub struct Voice {
    pub active: bool,
    pub sample_id: usize,
    pub position: f64,
    pub pitch_ratio: f64,
    pub gain_l: f32,
    pub gain_r: f32,
    pub group: Option<u32>,
    pub choking: bool,
    pub choke_coeff: f32,
    pub age: u64,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            active: false,
            sample_id: 0,
            position: 0.0,
            pitch_ratio: 1.0,
            gain_l: 0.0,
            gain_r: 0.0,
            group: None,
            choking: false,
            choke_coeff: 1.0,
            age: 0,
        }
    }
}

pub struct VoicePool {
    pub voices: Vec<Voice>,
    age_counter: u64,
}

impl VoicePool {
    pub fn new(capacity: usize) -> Self {
        Self {
            voices: vec![Voice::default(); capacity],
            age_counter: 0,
        }
    }

    pub fn trigger(
        &mut self,
        sample_id: usize,
        gain: f32,
        pan: f32,
        group: Option<u32>,
        sample_rate: u32,
        target_sample_rate: u32,
    ) {
        self.age_counter += 1;
        let pitch_ratio = sample_rate as f64 / target_sample_rate as f64;

        // Equal-power / linear pan
        let pan_norm = (pan.clamp(-1.0, 1.0) + 1.0) * 0.5;
        let gain_l = gain * (1.0 - pan_norm);
        let gain_r = gain * pan_norm;

        // Find inactive voice, or steal oldest
        let mut target_idx = None;
        let mut oldest_age = u64::MAX;
        let mut oldest_idx = 0;

        for (i, v) in self.voices.iter().enumerate() {
            if !v.active {
                target_idx = Some(i);
                break;
            }
            if v.age < oldest_age {
                oldest_age = v.age;
                oldest_idx = i;
            }
        }

        let idx = target_idx.unwrap_or(oldest_idx);
        self.voices[idx] = Voice {
            active: true,
            sample_id,
            position: 0.0,
            pitch_ratio,
            gain_l,
            gain_r,
            group,
            choking: false,
            choke_coeff: 1.0,
            age: self.age_counter,
        };
    }

    /// Triggers smooth exponential click-free choke on all voices belonging to a group
    pub fn choke_group(&mut self, group: u32, fade_ms: f32, sample_rate: f32) {
        let fade_samples = (fade_ms * 0.001 * sample_rate).max(1.0);
        // Exponential decay coefficient per sample: drops to -60dB (0.001) over fade_samples
        let choke_coeff = (0.001f32).powf(1.0 / fade_samples);

        for v in self.voices.iter_mut() {
            if v.active && v.group == Some(group) {
                v.choking = true;
                v.choke_coeff = choke_coeff;
            }
        }
    }

    /// Renders one stereo audio frame and advances all active voices
    #[inline(always)]
    pub fn process_frame(&mut self, samples: &[SampleBuffer]) -> (f32, f32) {
        let mut out_l = 0.0f32;
        let mut out_r = 0.0f32;

        for v in self.voices.iter_mut() {
            if !v.active {
                continue;
            }

            let buf = match samples.get(v.sample_id) {
                Some(b) => b,
                None => {
                    v.active = false;
                    continue;
                }
            };

            let pos = v.position;
            let idx = pos as usize;

            if idx + 1 >= buf.frames {
                v.active = false;
                continue;
            }

            // Linear interpolation
            let frac = (pos - idx as f64) as f32;
            let l0 = buf.data[idx * 2];
            let r0 = buf.data[idx * 2 + 1];
            let l1 = buf.data[(idx + 1) * 2];
            let r1 = buf.data[(idx + 1) * 2 + 1];

            let sample_l = l0 + frac * (l1 - l0);
            let sample_r = r0 + frac * (r1 - r0);

            out_l += sample_l * v.gain_l;
            out_r += sample_r * v.gain_r;

            // Handle exponential choke damping
            if v.choking {
                v.gain_l *= v.choke_coeff;
                v.gain_r *= v.choke_coeff;
                if v.gain_l.abs() < 1e-4 && v.gain_r.abs() < 1e-4 {
                    v.active = false;
                }
            }

            v.position += v.pitch_ratio;
        }

        (out_l, out_r)
    }
}
