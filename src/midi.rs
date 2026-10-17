use crate::settings::Settings;

pub struct MidiProcessor {
    pub pedal_cc4: f32,
    pub last_hit_cymbal_group: Option<u32>,
}

#[derive(Debug, Clone, Copy)]
pub enum EngineEvent {
    Trigger {
        note: u8,
        velocity: u8,
        gain: f32,
    },
    ChokeGroup {
        group: u32,
        fade_ms: f32,
    },
}

impl MidiProcessor {
    pub fn new() -> Self {
        Self {
            pedal_cc4: 0.0,
            last_hit_cymbal_group: None,
        }
    }

    /// Handles continuous CC (Roland FD-8 pedal sends CC4)
    pub fn handle_cc(&mut self, cc: u8, value_norm: f32, settings: &Settings) -> Option<EngineEvent> {
        if cc == settings.pads.hihat.pedal_cc {
            let was_open = self.pedal_cc4 < settings.pads.hihat.closed_threshold;
            self.pedal_cc4 = value_norm;
            let is_closed = self.pedal_cc4 >= settings.pads.hihat.closed_threshold;

            // Choke open hi-hat when foot clamps down
            if was_open && is_closed {
                return Some(EngineEvent::ChokeGroup {
                    group: settings.pads.hihat.choke_group,
                    fade_ms: settings.pads.hihat.choke_fade_ms,
                });
            }
        }
        None
    }

    /// Handles Polyphonic Aftertouch (Roland cymbal grab sends PolyPressure on note)
    pub fn handle_poly_pressure(&mut self, note: u8, pressure: f32, settings: &Settings) -> Option<EngineEvent> {
        if pressure < 0.1 {
            return None;
        }

        // Crash 1
        if note == settings.pads.crash1.bow_note || note == settings.pads.crash1.edge_note {
            return Some(EngineEvent::ChokeGroup {
                group: settings.pads.crash1.choke_group,
                fade_ms: settings.pads.crash1.choke_fade_ms,
            });
        }

        // Ride (3-zone: bow, edge, bell)
        if note == settings.pads.ride.bow_note
            || note == settings.pads.ride.edge_note
            || note == settings.pads.ride.bell_note
        {
            return Some(EngineEvent::ChokeGroup {
                group: settings.pads.ride.choke_group,
                fade_ms: settings.pads.ride.choke_fade_ms,
            });
        }

        // Crash 2 / Aux
        if note == settings.pads.crash2_aux.bow_note || note == settings.pads.crash2_aux.edge_note {
            return Some(EngineEvent::ChokeGroup {
                group: settings.pads.crash2_aux.choke_group,
                fade_ms: settings.pads.crash2_aux.choke_fade_ms,
            });
        }

        None
    }

    /// Handles Channel Aftertouch
    pub fn handle_channel_pressure(&mut self, pressure: f32, settings: &Settings) -> Option<EngineEvent> {
        if pressure > 0.1 {
            if let Some(group) = self.last_hit_cymbal_group {
                return Some(EngineEvent::ChokeGroup {
                    group,
                    fade_ms: settings.engine.default_choke_fade_ms,
                });
            }
        }
        None
    }

    /// Translates incoming NoteOn, resolving Hi-Hat pedal position and velocity curves
    pub fn handle_note_on(&mut self, note: u8, raw_vel: f32, settings: &Settings) -> (EngineEvent, Option<EngineEvent>) {
        let vel_u8 = (raw_vel * 127.0).clamp(1.0, 127.0) as u8;
        let mut final_note = note;
        let mut choke_event = None;

        let hh = &settings.pads.hihat;

        // 1. Hi-Hat resolution based on continuous CC4 pedal position
        if note == hh.bow_open_note || note == hh.bow_closed_note {
            final_note = if self.pedal_cc4 >= hh.closed_threshold {
                hh.bow_closed_note
            } else {
                hh.bow_open_note
            };
        } else if note == hh.edge_open_note || note == hh.edge_closed_note {
            final_note = if self.pedal_cc4 >= hh.closed_threshold {
                hh.edge_closed_note
            } else {
                hh.edge_open_note
            };
        } else if note == hh.foot_chick_note {
            final_note = hh.foot_chick_note;
            // Foot chick chokes previous ringing open hi-hat
            choke_event = Some(EngineEvent::ChokeGroup {
                group: hh.choke_group,
                fade_ms: hh.choke_fade_ms,
            });
        }

        // 2. Track last struck cymbal for channel pressure choke fallback
        if note == settings.pads.crash1.bow_note || note == settings.pads.crash1.edge_note {
            self.last_hit_cymbal_group = Some(settings.pads.crash1.choke_group);
        } else if note == settings.pads.ride.bow_note
            || note == settings.pads.ride.edge_note
            || note == settings.pads.ride.bell_note
        {
            self.last_hit_cymbal_group = Some(settings.pads.ride.choke_group);
        } else if note == settings.pads.crash2_aux.bow_note || note == settings.pads.crash2_aux.edge_note {
            self.last_hit_cymbal_group = Some(settings.pads.crash2_aux.choke_group);
        }

        // 3. Apply velocity curve
        let gain = Self::apply_curve(raw_vel, &settings.pads.snare.velocity_curve);

        let trigger_event = EngineEvent::Trigger {
            note: final_note,
            velocity: vel_u8,
            gain,
        };

        (trigger_event, choke_event)
    }

    fn apply_curve(vel_norm: f32, curve: &str) -> f32 {
        match curve {
            "logarithmic" => vel_norm.powf(0.65),
            "exponential" => vel_norm.powf(1.5),
            _ => vel_norm,
        }
    }
}
