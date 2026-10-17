use nice_ekit::midi::{EngineEvent, MidiProcessor};
use nice_ekit::sample::SampleBank;
use nice_ekit::settings::Settings;
use nice_ekit::sfz::SfzInstrument;
use nice_ekit::voice::VoicePool;

#[test]
fn test_sfz_parser_and_sample_loading() {
    let mut bank = SampleBank::new();
    let sfz_path = "kits/default.sfz";
    let inst = SfzInstrument::load(sfz_path, &mut bank).expect("Failed to load default.sfz");

    assert!(!inst.regions.is_empty(), "SFZ should contain regions");
    assert!(!bank.samples.is_empty(), "Sample bank should contain decoded WAV audio");

    println!("Loaded {} regions into sample bank", inst.regions.len());
}

#[test]
fn test_voice_pool_rendering_and_choking() {
    let mut bank = SampleBank::new();
    let mut inst = SfzInstrument::load("kits/default.sfz", &mut bank).unwrap();
    let mut pool = VoicePool::new(64);

    // Trigger Crash 1 (key 49)
    let region = inst.trigger(49, 100).expect("Should find Crash 1 region");
    pool.trigger(
        region.sample_id,
        1.0,
        0.0,
        region.group,
        48000,
        48000,
    );

    // Verify voice is active and producing sound
    let (l, r) = pool.process_frame(&bank.samples);
    assert!(l.abs() > 0.0 || r.abs() > 0.0, "Active voice should output non-zero audio");

    // Choke group 2 (Crash 1) with 10ms fade
    pool.choke_group(2, 10.0, 48000.0);

    // Process 48000 * 0.015 = 720 frames (well past the 10ms fade)
    for _ in 0..1000 {
        pool.process_frame(&bank.samples);
    }

    // Voice should now be silenced without digital clicks
    let active_count = pool.voices.iter().filter(|v| v.active).count();
    assert_eq!(active_count, 0, "Choked voice should become inactive after fade completes");
}

#[test]
fn test_hihat_continuous_cc4_choke() {
    let mut midi = MidiProcessor::new();
    let settings = Settings::default();

    // Start with pedal open (CC4 = 0.0)
    let evt1 = midi.handle_cc(4, 0.0, &settings);
    assert!(evt1.is_none());

    // Step down hard on pedal (CC4 = 0.95 >= closed_threshold 0.85)
    let evt2 = midi.handle_cc(4, 0.95, &settings);
    match evt2 {
        Some(EngineEvent::ChokeGroup { group, .. }) => {
            assert_eq!(group, 1, "Clamping hi-hat pedal should choke Group 1");
        }
        _ => panic!("Expected ChokeGroup event on pedal close"),
    }
}

#[test]
fn test_ride_three_zones_and_choke() {
    let mut midi = MidiProcessor::new();
    let settings = Settings::default();

    // Bow (51)
    let (trig_bow, _) = midi.handle_note_on(51, 0.8, &settings);
    if let EngineEvent::Trigger { note, .. } = trig_bow {
        assert_eq!(note, 51);
    }

    // Bell (53)
    let (trig_bell, _) = midi.handle_note_on(53, 0.9, &settings);
    if let EngineEvent::Trigger { note, .. } = trig_bell {
        assert_eq!(note, 53);
    }

    // Edge (59)
    let (trig_edge, _) = midi.handle_note_on(59, 0.85, &settings);
    if let EngineEvent::Trigger { note, .. } = trig_edge {
        assert_eq!(note, 59);
    }

    // Grab edge (Polyphonic aftertouch on 59)
    let choke = midi.handle_poly_pressure(59, 1.0, &settings);
    match choke {
        Some(EngineEvent::ChokeGroup { group, .. }) => {
            assert_eq!(group, 3, "Grabbing Ride should choke Group 3");
        }
        _ => panic!("Expected ChokeGroup for Ride grab"),
    }
}
