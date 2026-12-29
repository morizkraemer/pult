//! Built-in shows. `default_show()` is the standard show pultd starts with
//! (ten Showtec Sunstrip Active). `sample_show()` is a small generic patch the tests
//! are written against.

use crate::attribute::{Attribute::*, PresetKind};
use crate::model::*;
use std::collections::BTreeMap;

fn ch(attribute: crate::Attribute, offset: u16) -> ChannelDef {
    ChannelDef {
        attribute,
        offset,
        fine: None,
        default: 0.0,
        cell: 0,
        ranges: vec![],
        physical: None,
    }
}

fn vals(pairs: &[(crate::Attribute, f32)]) -> AttributeValues {
    pairs.iter().cloned().collect()
}

fn fixture(id: u32, name: &str, ty: &str, mode: &str, address: u16) -> Fixture {
    Fixture {
        id: FixtureId::new(id),
        name: name.into(),
        fixture_type: ty.into(),
        mode: mode.into(),
        patch: Some(DmxAddress {
            universe: 1,
            address,
        }),
        position: None,
        invert_pan: false,
        invert_tilt: false,
        reverse_cells: false,
        rotation: None,
        dmx_curves: Default::default(),
        defaults: Default::default(),
        default_presets: Default::default(),
    }
}

fn preset(id: PresetId, name: &str, kind: PresetKind, global: AttributeValues) -> Preset {
    Preset::with_values(id, name, kind, global, BTreeMap::new(), BTreeMap::new())
}

fn line(group: GroupId, content: LineContent) -> CueLine {
    CueLine {
        target: Target::Group(group),
        content,
        fade: None,
        delay: None,
        ..Default::default()
    }
}

pub fn sample_types() -> Vec<FixtureType> {
    vec![
        FixtureType {
            look: None,
            id: "generic/dimmer".into(),
            manufacturer: "Generic".into(),
            name: "Dimmer".into(),
            modes: vec![Mode {
                name: "1ch".into(),
                footprint: 1,
                channels: vec![ch(Dimmer, 0)],
                virtual_dimmer: false,
                dmx_curves: Default::default(),
                cell_grid: Default::default(),
            }],
        },
        FixtureType {
            look: None,
            id: "generic/rgb".into(),
            manufacturer: "Generic".into(),
            name: "RGB".into(),
            modes: vec![Mode {
                name: "3ch".into(),
                footprint: 3,
                channels: vec![ch(ColorR, 0), ch(ColorG, 1), ch(ColorB, 2)],
                virtual_dimmer: true,
                dmx_curves: Default::default(),
                cell_grid: Default::default(),
            }],
        },
        FixtureType {
            look: None,
            id: "generic/rgbw-dim".into(),
            manufacturer: "Generic".into(),
            name: "RGBW + Dimmer".into(),
            modes: vec![Mode {
                name: "5ch".into(),
                footprint: 5,
                channels: vec![
                    ch(Dimmer, 0),
                    ch(ColorR, 1),
                    ch(ColorG, 2),
                    ch(ColorB, 3),
                    ch(ColorW, 4),
                ],
                virtual_dimmer: false,
                dmx_curves: Default::default(),
                cell_grid: Default::default(),
            }],
        },
        FixtureType {
            look: None,
            id: "sample/spot".into(),
            manufacturer: "Sample".into(),
            name: "Spot".into(),
            modes: vec![Mode {
                name: "10ch".into(),
                footprint: 10,
                channels: vec![
                    ChannelDef {
                        attribute: Pan,
                        offset: 0,
                        fine: Some(1),
                        default: 0.5,
                        cell: 0,
                        ranges: vec![],
                        physical: Some([-270.0, 270.0]),
                    },
                    ChannelDef {
                        attribute: Tilt,
                        offset: 2,
                        fine: Some(3),
                        default: 0.5,
                        cell: 0,
                        ranges: vec![],
                        physical: Some([-135.0, 135.0]),
                    },
                    ch(Dimmer, 4),
                    ChannelDef {
                        attribute: Shutter,
                        offset: 5,
                        fine: None,
                        default: 1.0,
                        cell: 0,
                        ranges: vec![],
                        physical: None,
                    },
                    ch(ColorR, 6),
                    ch(ColorG, 7),
                    ch(ColorB, 8),
                    ChannelDef {
                        attribute: Zoom,
                        offset: 9,
                        fine: None,
                        default: 0.5,
                        cell: 0,
                        ranges: vec![],
                        physical: None,
                    },
                ],
                virtual_dimmer: false,
                dmx_curves: Default::default(),
                cell_grid: Default::default(),
            }],
        },
    ]
}

pub fn sample_show() -> Show {
    let mut show = Show::empty("Sample");
    show.fixture_types = sample_types();
    show.fixtures = vec![
        fixture(1, "Dim 1", "generic/dimmer", "1ch", 1),
        fixture(2, "Dim 2", "generic/dimmer", "1ch", 2),
        fixture(11, "RGB 1", "generic/rgb", "3ch", 11),
        fixture(12, "RGB 2", "generic/rgb", "3ch", 14),
        fixture(13, "RGB 3", "generic/rgb", "3ch", 17),
        fixture(14, "RGB 4", "generic/rgb", "3ch", 20),
        fixture(21, "Wash 1", "generic/rgbw-dim", "5ch", 31),
        fixture(22, "Wash 2", "generic/rgbw-dim", "5ch", 36),
        fixture(31, "Spot 1", "sample/spot", "10ch", 51),
        fixture(32, "Spot 2", "sample/spot", "10ch", 61),
    ];
    show.groups = vec![
        Group {
            appearance: None,
            id: 1,
            name: "RGB".into(),
            fixtures: crate::fids([11, 12, 13, 14]),
            grid: Vec::new(),
        },
        Group {
            appearance: None,
            id: 2,
            name: "Spots".into(),
            fixtures: crate::fids([31, 32]),
            grid: Vec::new(),
        },
        Group {
            appearance: None,
            id: 3,
            name: "Washes".into(),
            fixtures: crate::fids([21, 22]),
            grid: Vec::new(),
        },
        Group {
            appearance: None,
            id: 4,
            name: "Dimmers".into(),
            fixtures: crate::fids([1, 2]),
            grid: Vec::new(),
        },
        Group {
            appearance: None,
            id: 5,
            name: "All".into(),
            fixtures: crate::fids([1, 2, 11, 12, 13, 14, 21, 22, 31, 32]),
            grid: Vec::new(),
        },
    ];
    show.presets = vec![
        preset(1, "Full", PresetKind::Dimmer, vals(&[(Dimmer, 1.0)])),
        preset(
            2,
            "Red",
            PresetKind::Color,
            vals(&[(ColorR, 1.0), (ColorG, 0.0), (ColorB, 0.0), (ColorW, 0.0)]),
        ),
        preset(
            3,
            "Blue",
            PresetKind::Color,
            vals(&[(ColorR, 0.0), (ColorG, 0.0), (ColorB, 1.0), (ColorW, 0.0)]),
        ),
        preset(
            4,
            "White",
            PresetKind::Color,
            vals(&[(ColorR, 1.0), (ColorG, 1.0), (ColorB, 1.0), (ColorW, 1.0)]),
        ),
        preset(
            5,
            "Center",
            PresetKind::Position,
            vals(&[(Pan, 0.5), (Tilt, 0.5)]),
        ),
        preset(6, "Half", PresetKind::Dimmer, vals(&[(Dimmer, 0.5)])),
    ];
    show.sequences = vec![
        Sequence {
            appearance: None,
            id: 1,
            name: "Main".into(),
            tracking: false,
            wrap: true,
            off_fade: 0.0,
            auto_start: true,
            auto_stop: true,
            priority: Priority::Normal,
            mib: false,
            cues: vec![
                Cue {
                    id: 0,
                    note: String::new(),
                    number: 1.0,
                    name: "Warm".into(),
                    fade: 2.0,
                    delay: 0.0,
                    trigger: Trigger::Go,
                    lines: vec![
                        line(5, LineContent::Preset(1)),
                        line(1, LineContent::Preset(2)),
                        line(3, LineContent::Preset(4)),
                    ],
                    ..Default::default()
                },
                Cue {
                    id: 0,
                    note: String::new(),
                    number: 2.0,
                    name: "Blue".into(),
                    fade: 3.0,
                    delay: 0.0,
                    trigger: Trigger::Go,
                    lines: vec![
                        line(5, LineContent::Preset(1)),
                        line(1, LineContent::Preset(3)),
                        line(3, LineContent::Preset(3)),
                        line(2, LineContent::Preset(5)),
                    ],
                    ..Default::default()
                },
                Cue {
                    id: 0,
                    note: String::new(),
                    number: 3.0,
                    name: "Dimmers only".into(),
                    fade: 1.0,
                    delay: 0.0,
                    trigger: Trigger::Go,
                    lines: vec![line(4, LineContent::Values(vals(&[(Dimmer, 1.0)])))],
                    ..Default::default()
                },
            ],
            off_when_overridden: false,
            off_trigger: Default::default(),
            exclusive_group: None,
            speed_master: None,
            rate_master: None,
            restart: Default::default(),
        },
        Sequence {
            appearance: None,
            id: 2,
            name: "Spots".into(),
            tracking: true,
            wrap: true,
            off_fade: 0.0,
            auto_start: true,
            auto_stop: true,
            priority: Priority::Normal,
            mib: false,
            cues: vec![
                Cue {
                    id: 0,
                    note: String::new(),
                    number: 1.0,
                    name: "Red spots".into(),
                    fade: 0.0,
                    delay: 0.0,
                    trigger: Trigger::Go,
                    lines: vec![
                        line(2, LineContent::Preset(1)),
                        line(2, LineContent::Preset(2)),
                    ],
                    ..Default::default()
                },
                Cue {
                    id: 0,
                    note: String::new(),
                    number: 2.0,
                    name: "Pan left".into(),
                    fade: 1.0,
                    delay: 0.0,
                    trigger: Trigger::Wait { seconds: 2.0 },
                    lines: vec![line(2, LineContent::Values(vals(&[(Pan, 0.25)])))],
                    ..Default::default()
                },
            ],
            off_when_overridden: false,
            off_trigger: Default::default(),
            exclusive_group: None,
            speed_master: None,
            rate_master: None,
            restart: Default::default(),
        },
    ];
    show.legacy_phasers = vec![
        Phaser {
            id: 1,
            name: "Dimmer wave".into(),
            steps: vec![
                PhaserStep::new(vals(&[(Dimmer, 1.0)])),
                PhaserStep::new(vals(&[(Dimmer, 0.0)])),
            ],
            mode: PhaserMode::Absolute,
            bpm: 60.0,
            phase_from: 0.0,
            phase_to: 360.0,
            // One cycle per beat, as phasers were before MA3 beats.
            width: 0.5,
            measure: Some(1.0),
            transition: 1.0,
            speed_master: None,
            size: 1.0,
            wings: 0,
            blocks: 0,
            on_stop: Default::default(),
            stop_fade: 1.0,
            legacy_ref: false,
            from_preset: None,
            ..Phaser::default()
        },
        Phaser {
            id: 2,
            name: "Pan sway".into(),
            steps: vec![
                PhaserStep::new(vals(&[(Pan, 0.1)])),
                PhaserStep::new(vals(&[(Pan, -0.1)])),
            ],
            mode: PhaserMode::Relative,
            bpm: 30.0,
            phase_from: 0.0,
            phase_to: 0.0,
            // One cycle per beat, as phasers were before MA3 beats.
            width: 0.5,
            measure: Some(1.0),
            transition: 1.0,
            speed_master: None,
            size: 1.0,
            wings: 0,
            blocks: 0,
            on_stop: Default::default(),
            stop_fade: 1.0,
            legacy_ref: false,
            from_preset: None,
            ..Phaser::default()
        },
    ];
    show.sequences.push(Sequence {
        appearance: None,
        id: 3,
        name: "FX".into(),
        tracking: false,
        wrap: true,
        off_fade: 1.0,
        auto_start: true,
        auto_stop: true,
        priority: Priority::Normal,
        mib: false,
        cues: vec![Cue {
            id: 0,
            note: String::new(),
            number: 1.0,
            name: "Wave + sway".into(),
            fade: 0.0,
            delay: 0.0,
            trigger: Trigger::Go,
            lines: vec![
                line(1, LineContent::Preset(2)),
                line(1, LineContent::legacy_phaser(1)),
                line(2, LineContent::Preset(1)),
                line(2, LineContent::legacy_phaser(2)),
            ],
            ..Default::default()
        }],
        off_when_overridden: false,
        off_trigger: Default::default(),
        exclusive_group: None,
        speed_master: None,
        rate_master: None,
        restart: Default::default(),
    });
    show.executors = vec![
        Executor {
            release: Default::default(),
            travel: Default::default(),
            id: 1,
            page: 1,
            slot: 101,
            assignment: Assignment::Sequence(1),
            fader: FaderFunction::Master,
            keys: default_keys(),
            fixed: false,
            turns: Default::default(),
        },
        Executor {
            release: Default::default(),
            travel: Default::default(),
            id: 2,
            page: 1,
            slot: 102,
            assignment: Assignment::Sequence(2),
            fader: FaderFunction::Master,
            keys: default_keys(),
            fixed: false,
            turns: Default::default(),
        },
        Executor {
            release: Default::default(),
            travel: Default::default(),
            id: 9,
            page: 1,
            slot: 108,
            assignment: Assignment::GroupMaster(1),
            fader: FaderFunction::Master,
            keys: default_keys(),
            fixed: false,
            turns: Default::default(),
        },
        Executor {
            release: Default::default(),
            travel: Default::default(),
            id: 10,
            page: 1,
            slot: 110,
            assignment: Assignment::GrandMaster,
            fader: FaderFunction::Master,
            keys: default_keys(),
            fixed: false,
            turns: Default::default(),
        },
        Executor {
            release: Default::default(),
            travel: Default::default(),
            id: 3,
            page: 1,
            slot: 103,
            assignment: Assignment::Sequence(3),
            fader: FaderFunction::Master,
            keys: default_keys(),
            fixed: false,
            turns: Default::default(),
        },
        Executor {
            release: Default::default(),
            travel: Default::default(),
            id: 11,
            page: 1,
            slot: 109,
            assignment: Assignment::SpeedMaster(1),
            fader: FaderFunction::Master,
            keys: default_keys(),
            fixed: false,
            turns: Default::default(),
        },
        Executor {
            release: Default::default(),
            travel: Default::default(),
            id: 21,
            page: 2,
            slot: 101,
            assignment: Assignment::Sequence(2),
            fader: FaderFunction::Temp,
            keys: default_keys(),
            fixed: false,
            turns: Default::default(),
        },
    ];
    // Phasers are preset content (MA3): the pool above becomes presets.
    show.migrate_legacy_phasers();
    // MA3 Sequence Setting Speed Master: phasers in every sequence follow
    // speed master 1 (on executor 109).
    for s in &mut show.sequences {
        s.speed_master = Some(1);
        s.order_cues(); // stable cue ids, as a loaded show has them
    }
    show
}

// ------------------------------------------------------------------------
// The standard show: what pultd starts with when no show is saved.

/// Martin MAC Viper AirFX, converted from the Open Fixture Library (MIT).
/// Modes "Basic" (20 ch) and "Extended" (33 ch).
pub fn viper_type() -> FixtureType {
    serde_json::from_str(include_str!("../fixtures/martin-mac-viper-airfx.json"))
        .expect("bundled MAC Viper AirFX type is valid")
}

/// Showtec Sunstrip Active, written by hand: mode "10 Channel" is one
/// dimmer per lamp, each lamp a cell (`301.1` … `301.10`).
pub fn sunstrip_type() -> FixtureType {
    serde_json::from_str(include_str!("../fixtures/showtec-sunstrip-active.json"))
        .expect("bundled Sunstrip Active type is valid")
}

/// Fixture types that ship with Pult (offered in the local library).
pub fn builtin_types() -> Vec<FixtureType> {
    vec![viper_type(), sunstrip_type()]
}

pub const SUNSTRIP: &str = "showtec/sunstrip-active";
pub const SUNSTRIP_MODE: &str = "10 Channel";

pub const VIPER: &str = "martin/mac-viper-airfx";
pub const VIPER_MODE: &str = "Extended";

fn numbered(
    id: PresetId,
    number: u16,
    name: &str,
    kind: PresetKind,
    global: AttributeValues,
) -> Preset {
    Preset {
        number: Some(number),
        ..preset(id, name, kind, global)
    }
}

fn phaser(
    id: PhaserId,
    name: &str,
    mode: PhaserMode,
    bpm: f32,
    steps: Vec<AttributeValues>,
) -> Phaser {
    let n = steps.len().max(1) as f32;
    Phaser {
        id,
        name: name.into(),
        steps: steps.into_iter().map(PhaserStep::new).collect(),
        mode,
        bpm,
        phase_from: 0.0,
        phase_to: 360.0,
        // One cycle per beat (Measure 1), each step an equal share.
        width: 1.0 / n,
        measure: Some(1.0),
        transition: 1.0,
        speed_master: None,
        size: 1.0,
        wings: 0,
        blocks: 0,
        on_stop: Default::default(),
        stop_fade: 1.0,
        legacy_ref: false,
        from_preset: None,
        ..Phaser::default()
    }
}

/// Ten Showtec Sunstrip Active (10 Channel: one dimmer per lamp, each lamp
/// a cell) back to back on universe 1: fixtures 1-10 at 1.001, 1.011 …
/// 1.091, cells 1.1 … 10.10. Groups, dimmer presets, phasers across the
/// lamps, four sequences and a page of executors to play with.
pub fn default_show() -> Show {
    let mut show = Show::empty("Pult");
    show.fixture_types = vec![sunstrip_type()];
    show.fixtures = (1..=10u32)
        .map(|i| {
            fixture(
                i,
                &format!("Sunstrip {i}"),
                SUNSTRIP,
                SUNSTRIP_MODE,
                1 + (i as u16 - 1) * 10,
            )
        })
        .collect();
    let group = |id, name: &str, fixtures: Vec<FixtureId>| Group {
        appearance: None,
        id,
        name: name.into(),
        fixtures,
        grid: Vec::new(),
    };
    let lamps = |strips: &[u32], cells: &[u16]| -> Vec<FixtureId> {
        strips
            .iter()
            .flat_map(|&f| cells.iter().map(move |&c| FixtureId::cell(f, c)))
            .collect()
    };
    let all: Vec<u32> = (1..=10).collect();
    show.groups = vec![
        group(1, "All Sunstrips", crate::fids(1..=10)),
        group(2, "Odd", crate::fids([1, 3, 5, 7, 9])),
        group(3, "Even", crate::fids([2, 4, 6, 8, 10])),
        group(4, "Left", crate::fids(1..=5)),
        group(5, "Right", crate::fids(6..=10)),
        // Every lamp, strip by strip: phasers on it run across the whole
        // rig lamp by lamp.
        group(6, "All lamps", lamps(&all, &(1..=10).collect::<Vec<_>>())),
        group(7, "Odd lamps", lamps(&all, &[1, 3, 5, 7, 9])),
        group(8, "Even lamps", lamps(&all, &[2, 4, 6, 8, 10])),
        group(9, "Outer lamps", lamps(&all, &[1, 10])),
    ];

    show.presets = vec![
        numbered(1, 1, "Full", PresetKind::Dimmer, vals(&[(Dimmer, 1.0)])),
        numbered(2, 2, "Half", PresetKind::Dimmer, vals(&[(Dimmer, 0.5)])),
        numbered(3, 3, "Glow", PresetKind::Dimmer, vals(&[(Dimmer, 0.15)])),
        numbered(4, 4, "Off", PresetKind::Dimmer, vals(&[(Dimmer, 0.0)])),
    ];
    show.legacy_phasers = vec![
        phaser(
            1,
            "Dimmer wave",
            PhaserMode::Absolute,
            30.0,
            vec![vals(&[(Dimmer, 1.0)]), vals(&[(Dimmer, 0.0)])],
        ),
        // A hard chase, lamp by lamp.
        Phaser {
            transition: 0.0,
            ..phaser(
                2,
                "Lamp chase",
                PhaserMode::Absolute,
                30.0,
                vec![vals(&[(Dimmer, 1.0)]), vals(&[(Dimmer, 0.0)])],
            )
        },
        // Mirror wave: from the middle of the rig out.
        Phaser {
            wings: 2,
            ..phaser(
                3,
                "Wings wave",
                PhaserMode::Absolute,
                40.0,
                vec![vals(&[(Dimmer, 1.0)]), vals(&[(Dimmer, 0.0)])],
            )
        },
    ];

    let cue = |number: f64, name: &str, fade: f32, lines: Vec<CueLine>| Cue {
        id: 0,
        note: String::new(),
        number,
        name: name.into(),
        fade,
        delay: 0.0,
        trigger: Trigger::Go,
        lines,
        ..Default::default()
    };
    let seq = |id, name: &str, cues: Vec<Cue>| Sequence {
        appearance: None,
        id,
        name: name.into(),
        cues,
        tracking: false,
        wrap: true,
        off_fade: 1.0,
        auto_start: true,
        auto_stop: true,
        priority: Priority::Normal,
        mib: false,
        off_when_overridden: false,
        off_trigger: Default::default(),
        exclusive_group: None,
        speed_master: None,
        rate_master: None,
        restart: Default::default(),
    };
    use LineContent::Preset as P;
    let ph = LineContent::legacy_phaser;
    show.sequences = vec![
        seq(
            1,
            "Main",
            vec![
                cue(1.0, "Full", 2.0, vec![line(1, P(1))]),
                cue(2.0, "Odd lamps", 2.0, vec![line(7, P(1))]),
                cue(3.0, "Even lamps", 2.0, vec![line(8, P(1))]),
                cue(4.0, "Glow", 4.0, vec![line(1, P(3))]),
            ],
        ),
        seq(
            2,
            "Wave",
            vec![
                cue(1.0, "Wave", 1.0, vec![line(6, ph(1))]),
                cue(2.0, "Wings", 1.0, vec![line(6, ph(3))]),
            ],
        ),
        seq(
            3,
            "Chase",
            vec![cue(1.0, "Lamp chase", 0.0, vec![line(6, ph(2))])],
        ),
        Sequence {
            off_fade: 0.0,
            ..seq(
                4,
                "Blinder",
                vec![cue(1.0, "All full", 0.0, vec![line(1, P(1))])],
            )
        },
    ];
    let exec = |id, page, slot, assignment, fader, keys: Vec<KeyFunction>| Executor {
        release: Default::default(),
        travel: Default::default(),
        id,
        page,
        slot,
        assignment,
        fader,
        keys,
        fixed: false,
        turns: Default::default(),
    };
    use KeyFunction as K;
    let master = |id, slot, a| exec(id, 1, slot, a, FaderFunction::Master, default_keys());
    show.executors = vec![
        master(1, 101, Assignment::Sequence(1)),
        master(2, 102, Assignment::Sequence(2)),
        master(3, 103, Assignment::Sequence(3)),
        exec(
            4,
            1,
            104,
            Assignment::Sequence(4),
            FaderFunction::Master,
            vec![K::Flash, K::Temp, K::Off],
        ),
        master(9, 108, Assignment::GroupMaster(1)),
        master(10, 110, Assignment::GrandMaster),
        exec(
            11,
            1,
            109,
            Assignment::SpeedMaster(1),
            FaderFunction::Master,
            vec![K::Learn],
        ),
    ];
    // Phasers are preset content (MA3): Dimmer wave, Lamp chase and Wings
    // wave become Dimmer presets 1.5-1.7.
    show.migrate_legacy_phasers();
    // MA3 Sequence Setting Speed Master: phasers in every sequence follow
    // speed master 1 (on executor 109).
    for s in &mut show.sequences {
        s.speed_master = Some(1);
        s.order_cues(); // stable cue ids, as a loaded show has them
    }
    show
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::EngineState;

    #[test]
    fn default_show_is_ten_sunstrips() {
        let show = default_show();
        assert!(show.validate().is_empty(), "{:?}", show.validate());
        assert_eq!(show.fixtures.len(), 10);
        let last = show.fixture(10).unwrap().patch.unwrap();
        assert_eq!((last.universe, last.address), (1, 91));
        assert_eq!(show.group(6).unwrap().fixtures.len(), 100);
        assert_eq!(show.preset_at(1, 2).unwrap().name, "Half");
        // Round trip through JSON, as a saved show would.
        let back: Show = serde_json::from_str(&serde_json::to_string(&show).unwrap()).unwrap();
        assert_eq!(back, show);
    }

    #[test]
    fn default_show_plays() {
        let show = default_show();
        let mut st = EngineState::default();
        st.go(&show, 1, 0.0).unwrap();
        let u = &crate::render(&show, &st, 10.0).universes[&1];
        assert_eq!(&u[0..100], &[255; 100][..], "every lamp full");
        st.go(&show, 1, 10.0).unwrap(); // Odd lamps
        let u = &crate::render(&show, &st, 20.0).universes[&1];
        assert_eq!(&u[0..4], &[255, 0, 255, 0]);
        st.off(&show, 1, 20.0);
        st.go(&show, 3, 30.0).unwrap(); // lamp chase across 100 lamps
        let u = &crate::render(&show, &st, 40.0).universes[&1];
        let lit = u[0..100].iter().filter(|v| **v > 0).count();
        assert!(lit > 0 && lit < 100, "a chase lights some lamps: {lit}");
        for seq in [2, 4] {
            st.go(&show, seq, 40.0).unwrap();
        }
        crate::render(&show, &st, 41.0);
    }
}
