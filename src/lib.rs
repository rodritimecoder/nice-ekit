pub mod midi;
pub mod sample;
pub mod settings;
pub mod sfz;
pub mod voice;

use midi::{EngineEvent, MidiProcessor};
use nice_plug::prelude::*;
use sample::SampleBank;
use settings::Settings;
use sfz::SfzInstrument;
use std::num::NonZeroU32;
use std::sync::Arc;
use voice::VoicePool;

pub struct NiceEkit {
    params: Arc<NiceEkitParams>,
    settings: Settings,
    sample_bank: SampleBank,
    sfz: Option<SfzInstrument>,
    voice_pool: VoicePool,
    midi_processor: MidiProcessor,
    sample_rate: u32,
}

#[derive(Params)]
pub struct NiceEkitParams {
    #[id = "gain"]
    pub gain: FloatParam,
}

impl Default for NiceEkitParams {
    fn default() -> Self {
        Self {
            gain: FloatParam::new(
                "Master Gain",
                util::db_to_gain(0.0),
                FloatRange::gain_range(-30.0, 12.0),
            )
            .with_smoother(SmoothingStyle::Logarithmic(20.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_gain_to_db(1))
            .with_string_to_value(formatters::s2v_f32_gain_to_db()),
        }
    }
}

impl Default for NiceEkit {
    fn default() -> Self {
        let settings = Settings::load_or_default("settings.toml");
        let voice_limit = settings.engine.voice_limit;

        Self {
            params: Arc::new(NiceEkitParams::default()),
            settings,
            sample_bank: SampleBank::new(),
            sfz: None,
            voice_pool: VoicePool::new(voice_limit),
            midi_processor: MidiProcessor::new(),
            sample_rate: 48000,
        }
    }
}

impl Plugin for NiceEkit {
    const NAME: &'static str = "nice-ekit";
    const VENDOR: &'static str = "RustAudio";
    const URL: &'static str = "https://codeberg.org/RustAudio/nice-plug";
    const EMAIL: &'static str = "info@example.com";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    // Stereo master output, no input audio needed
    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: None,
        main_output_channels: NonZeroU32::new(2),
        aux_input_ports: &[],
        aux_output_ports: &[],
        names: PortNames::const_default(),
    }];

    const MIDI_INPUT: MidiConfig = MidiConfig::MidiCCs;
    const SAMPLE_ACCURATE_AUTOMATION: bool = true;

    type Editor = ();
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn activate(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl ActivateContext<Self>,
    ) -> bool {
        self.sample_rate = buffer_config.sample_rate as u32;

        // Try loading SFZ instrument if file exists
        let sfz_path = &self.settings.engine.sfz_path;
        if std::path::Path::new(sfz_path).is_file() {
            match SfzInstrument::load(sfz_path, &mut self.sample_bank) {
                Ok(inst) => {
                    self.sfz = Some(inst);
                }
                Err(e) => {
                    eprintln!("[nice-ekit] Warning: Failed to load SFZ {}: {}", sfz_path, e);
                }
            }
        }

        true
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let num_samples = buffer.samples();
        let mut sample_offset = 0;

        while let Some(event) = context.next_event() {
            let event_timing = event.timing() as usize;

            // Process audio frames up to the event timing
            if event_timing > sample_offset && event_timing <= num_samples {
                self.render_audio_slice(buffer, sample_offset..event_timing);
                sample_offset = event_timing;
            }

            // Handle incoming MIDI event
            match event {
                NoteEvent::NoteOn { key, velocity, .. } => {
                    let note_num = match key {
                        nice_plug::midi::Key::Number(k) => k,
                        nice_plug::midi::Key::Wildcard => 0,
                    };
                    let (trig, choke) =
                        self.midi_processor.handle_note_on(note_num, velocity, &self.settings);

                    if let Some(EngineEvent::ChokeGroup { group, fade_ms }) = choke {
                        self.voice_pool
                            .choke_group(group, fade_ms, self.sample_rate as f32);
                    }

                    if let EngineEvent::Trigger { note, velocity, gain } = trig {
                        if let Some(sfz) = &mut self.sfz {
                            if let Some(region) = sfz.trigger(note, velocity) {
                                let vol_gain = util::db_to_gain(region.volume_db);
                                let final_gain = gain * vol_gain;

                                // Choke any groups specified by off_by
                                if let Some(off_group) = region.off_by {
                                    self.voice_pool.choke_group(
                                        off_group,
                                        self.settings.engine.default_choke_fade_ms,
                                        self.sample_rate as f32,
                                    );
                                }

                                if let Some(sample_buf) = self.sample_bank.get(region.sample_id) {
                                    self.voice_pool.trigger(
                                        region.sample_id,
                                        final_gain,
                                        region.pan,
                                        region.group,
                                        sample_buf.sample_rate,
                                        self.sample_rate,
                                    );
                                }
                            }
                        }
                    }
                }
                NoteEvent::PolyPressure { key, pressure, .. } => {
                    let note_num = match key {
                        nice_plug::midi::Key::Number(k) => k,
                        nice_plug::midi::Key::Wildcard => 0,
                    };
                    if let Some(EngineEvent::ChokeGroup { group, fade_ms }) =
                        self.midi_processor.handle_poly_pressure(note_num, pressure, &self.settings)
                    {
                        self.voice_pool
                            .choke_group(group, fade_ms, self.sample_rate as f32);
                    }
                }
                NoteEvent::MidiChannelPressure { pressure, .. } => {
                    if let Some(EngineEvent::ChokeGroup { group, fade_ms }) =
                        self.midi_processor.handle_channel_pressure(pressure, &self.settings)
                    {
                        self.voice_pool
                            .choke_group(group, fade_ms, self.sample_rate as f32);
                    }
                }
                NoteEvent::MidiCC { cc, value, .. } => {
                    if let Some(EngineEvent::ChokeGroup { group, fade_ms }) =
                        self.midi_processor.handle_cc(cc, value, &self.settings)
                    {
                        self.voice_pool
                            .choke_group(group, fade_ms, self.sample_rate as f32);
                    }
                }
                _ => {}
            }
        }

        // Render remaining samples in buffer
        if sample_offset < num_samples {
            self.render_audio_slice(buffer, sample_offset..num_samples);
        }

        ProcessStatus::Normal
    }
}

impl NiceEkit {
    #[inline(always)]
    fn render_audio_slice(&mut self, buffer: &mut Buffer, range: std::ops::Range<usize>) {
        let master_gain = self.params.gain.smoothed.next();
        let samples = &self.sample_bank.samples;

        let slices = buffer.as_slice();
        let (left_slice, right_slice) = slices.split_at_mut(1);
        let left_chan = &mut left_slice[0][range.clone()];
        let right_chan = &mut right_slice[0][range];

        for i in 0..left_chan.len() {
            let (l, r) = self.voice_pool.process_frame(samples);
            left_chan[i] = l * master_gain;
            right_chan[i] = r * master_gain;
        }
    }
}

impl ClapPlugin for NiceEkit {
    const CLAP_ID: &'static str = "org.rustaudio.nice-ekit";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("Fast Roland TD-11 e-kit MIDI drum sampler with SFZ and click-free choking");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::Instrument,
        ClapFeature::Drum,
        ClapFeature::Stereo,
    ];
}

impl Vst3Plugin for NiceEkit {
    const VST3_CLASS_ID: [u8; 16] = *b"NiceEkitRoland11";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[
        Vst3SubCategory::Instrument,
        Vst3SubCategory::Drum,
        Vst3SubCategory::Stereo,
    ];
}

nice_export_clap!(NiceEkit);
nice_export_vst3!(NiceEkit);
