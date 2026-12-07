//! Built-in shows. `default_show()` is the standard show pultd starts with
//! (ten MAC Viper AirFX). `sample_show()` is a small generic patch the tests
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
    }
}

fn preset(id: PresetId, name: &str, kind: PresetKind, global: AttributeValues) -> Preset {
    Preset {
        id,
        number: None,
        name: name.into(),
        kind,
        global,
        per_type: BTreeMap::new(),
        per_fixture: BTreeMap::new(),
    }
}

fn line(group: GroupId, content: LineContent) -> CueLine {
    CueLine {
        target: Target::Group(group),
        content,
        fade: None,
        delay: None,
    }
}

pub fn sample_types() -> Vec<FixtureType> {
    vec![
        FixtureType {
            id: "generic/dimmer".into(),
            manufacturer: "Generic".into(),
            name: "Dimmer".into(),
            modes: vec![Mode {
                name: "1ch".into(),
                footprint: 1,
                channels: vec![ch(Dimmer, 0)],
                virtual_dimmer: false,
            }],
        },
        FixtureType {
            id: "generic/rgb".into(),
            manufacturer: "Generic".into(),
            name: "RGB".into(),
            modes: vec![Mode {
                name: "3ch".into(),
                footprint: 3,
                channels: vec![ch(ColorR, 0), ch(ColorG, 1), ch(ColorB, 2)],
                virtual_dimmer: true,
            }],
        },
        FixtureType {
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
            }],
        },
        FixtureType {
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
                    },
                    ChannelDef {
                        attribute: Tilt,
                        offset: 2,
                        fine: Some(3),
                        default: 0.5,
                        cell: 0,
                    },
                    ch(Dimmer, 4),
                    ChannelDef {
                        attribute: Shutter,
                        offset: 5,
                        fine: None,
                        default: 1.0,
                        cell: 0,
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
                    },
                ],
                virtual_dimmer: false,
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
            id: 1,
            name: "RGB".into(),
            fixtures: crate::fids([11, 12, 13, 14]),
        },
        Group {
            id: 2,
            name: "Spots".into(),
            fixtures: crate::fids([31, 32]),
        },
        Group {
            id: 3,
            name: "Washes".into(),
            fixtures: crate::fids([21, 22]),
        },
        Group {
            id: 4,
            name: "Dimmers".into(),
            fixtures: crate::fids([1, 2]),
        },
        Group {
            id: 5,
            name: "All".into(),
            fixtures: crate::fids([1, 2, 11, 12, 13, 14, 21, 22, 31, 32]),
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
                },
                Cue {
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
                },
                Cue {
                    note: String::new(),
                    number: 3.0,
                    name: "Dimmers only".into(),
                    fade: 1.0,
                    delay: 0.0,
                    trigger: Trigger::Go,
                    lines: vec![line(4, LineContent::Values(vals(&[(Dimmer, 1.0)])))],
                },
            ],
        },
        Sequence {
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
                },
                Cue {
                    note: String::new(),
                    number: 2.0,
                    name: "Pan left".into(),
                    fade: 1.0,
                    delay: 0.0,
                    trigger: Trigger::Wait { seconds: 2.0 },
                    lines: vec![line(2, LineContent::Values(vals(&[(Pan, 0.25)])))],
                },
            ],
        },
    ];
    show.phasers = vec![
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
            width: 1.0,
            transition: 1.0,
            speed_master: None,
            size: 1.0,
            wings: 0,
            blocks: 0,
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
            width: 1.0,
            transition: 1.0,
            speed_master: None,
            size: 1.0,
            wings: 0,
            blocks: 0,
        },
    ];
    show.sequences.push(Sequence {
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
            note: String::new(),
            number: 1.0,
            name: "Wave + sway".into(),
            fade: 0.0,
            delay: 0.0,
            trigger: Trigger::Go,
            lines: vec![
                line(1, LineContent::Preset(2)),
                line(1, LineContent::Phaser(1)),
                line(2, LineContent::Preset(1)),
                line(2, LineContent::Phaser(2)),
            ],
        }],
    });
    show.executors = vec![
        Executor {
            id: 1,
            page: 1,
            slot: 1,
            assignment: Assignment::Sequence(1),
            fader: FaderFunction::Master,
            keys: default_keys(),
        },
        Executor {
            id: 2,
            page: 1,
            slot: 2,
            assignment: Assignment::Sequence(2),
            fader: FaderFunction::Master,
            keys: default_keys(),
        },
        Executor {
            id: 9,
            page: 1,
            slot: 9,
            assignment: Assignment::GroupMaster(1),
            fader: FaderFunction::Master,
            keys: default_keys(),
        },
        Executor {
            id: 10,
            page: 1,
            slot: 10,
            assignment: Assignment::GrandMaster,
            fader: FaderFunction::Master,
            keys: default_keys(),
        },
        Executor {
            id: 3,
            page: 1,
            slot: 3,
            assignment: Assignment::Sequence(3),
            fader: FaderFunction::Master,
            keys: default_keys(),
        },
        Executor {
            id: 11,
            page: 1,
            slot: 11,
            assignment: Assignment::FxSpeed,
            fader: FaderFunction::Master,
            keys: default_keys(),
        },
        Executor {
            id: 21,
            page: 2,
            slot: 1,
            assignment: Assignment::Sequence(2),
            fader: FaderFunction::Temp,
            keys: default_keys(),
        },
    ];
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

pub const VIPER: &str = "martin/mac-viper-airfx";
pub const VIPER_MODE: &str = "Extended";

fn other(name: &str) -> crate::Attribute {
    crate::Attribute::Other(name.into())
}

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
    Phaser {
        id,
        name: name.into(),
        steps: steps.into_iter().map(PhaserStep::new).collect(),
        mode,
        bpm,
        phase_from: 0.0,
        phase_to: 360.0,
        width: 1.0,
        transition: 1.0,
        speed_master: None,
        size: 1.0,
        wings: 0,
        blocks: 0,
    }
}

/// Ten MAC Viper AirFX (Extended, 33 ch) back to back on universe 1:
/// fixtures 1-10 at 1.001, 1.034, … 1.298. Groups, presets in MA3 pools,
/// phasers, four sequences and a page of executors to play with.
pub fn default_show() -> Show {
    let mut show = Show::empty("Pult");
    show.fixture_types = vec![viper_type()];
    show.fixtures = (1..=10u32)
        .map(|i| {
            fixture(
                i,
                &format!("Viper {i}"),
                VIPER,
                VIPER_MODE,
                1 + (i as u16 - 1) * 33,
            )
        })
        .collect();
    let group = |id, name: &str, fixtures: Vec<FixtureId>| Group {
        id,
        name: name.into(),
        fixtures,
    };
    show.groups = vec![
        group(1, "All Vipers", crate::fids(1..=10)),
        group(2, "Odd", crate::fids([1, 3, 5, 7, 9])),
        group(3, "Even", crate::fids([2, 4, 6, 8, 10])),
        group(4, "Left", crate::fids(1..=5)),
        group(5, "Right", crate::fids(6..=10)),
    ];

    let (c, m, y, ctc) = (
        other("ColorSub_C"),
        other("ColorSub_M"),
        other("ColorSub_Y"),
        other("CTC"),
    );
    let cmy = |cv: f32, mv: f32, yv: f32, warm: f32| {
        vals(&[
            (c.clone(), cv),
            (m.clone(), mv),
            (y.clone(), yv),
            (ctc.clone(), warm),
        ])
    };
    // Fan: pan spread across the rig, per fixture.
    let mut fan = numbered(12, 2, "Fan", PresetKind::Position, vals(&[(Tilt, 0.5)]));
    let mut cross = numbered(13, 3, "Cross", PresetKind::Position, vals(&[(Tilt, 0.5)]));
    for i in 1..=10u32 {
        let spread = (i as f32 - 5.5) / 4.5; // -1 … 1
        fan.per_fixture
            .insert(FixtureId::new(i), vals(&[(Pan, 0.5 + spread * 0.08)]));
        cross
            .per_fixture
            .insert(FixtureId::new(i), vals(&[(Pan, 0.5 - spread * 0.08)]));
    }
    show.presets = vec![
        numbered(1, 1, "Full", PresetKind::Dimmer, vals(&[(Dimmer, 1.0)])),
        numbered(2, 2, "Half", PresetKind::Dimmer, vals(&[(Dimmer, 0.5)])),
        numbered(
            11,
            1,
            "Center",
            PresetKind::Position,
            vals(&[(Pan, 0.5), (Tilt, 0.5)]),
        ),
        fan,
        cross,
        numbered(21, 1, "White", PresetKind::Color, cmy(0.0, 0.0, 0.0, 0.0)),
        numbered(22, 2, "Red", PresetKind::Color, cmy(0.0, 1.0, 1.0, 0.0)),
        numbered(23, 3, "Blue", PresetKind::Color, cmy(1.0, 0.7, 0.0, 0.0)),
        numbered(24, 4, "Green", PresetKind::Color, cmy(1.0, 0.0, 1.0, 0.0)),
        numbered(25, 5, "Magenta", PresetKind::Color, cmy(0.0, 1.0, 0.0, 0.0)),
        numbered(26, 6, "Amber", PresetKind::Color, cmy(0.0, 0.35, 1.0, 0.0)),
        numbered(27, 7, "Warm", PresetKind::Color, cmy(0.0, 0.0, 0.0, 1.0)),
        // Shutter: 20-49 open, 50-200 strobe slow → fast.
        numbered(
            31,
            1,
            "Open",
            PresetKind::Beam,
            vals(&[(Shutter, 35.0 / 255.0), (Iris, 0.0)]),
        ),
        numbered(
            32,
            2,
            "Strobe",
            PresetKind::Beam,
            vals(&[(Shutter, 150.0 / 255.0)]),
        ),
        numbered(41, 1, "Wide", PresetKind::Focus, vals(&[(Zoom, 0.0)])),
        numbered(42, 2, "Narrow", PresetKind::Focus, vals(&[(Zoom, 1.0)])),
    ];
    show.phasers = vec![
        phaser(
            1,
            "Dimmer wave",
            PhaserMode::Absolute,
            60.0,
            vec![vals(&[(Dimmer, 1.0)]), vals(&[(Dimmer, 0.0)])],
        ),
        Phaser {
            phase_to: 0.0,
            ..phaser(
                2,
                "Pan sway",
                PhaserMode::Relative,
                30.0,
                vec![vals(&[(Pan, 0.05)]), vals(&[(Pan, -0.05)])],
            )
        },
        phaser(
            3,
            "Circle",
            PhaserMode::Relative,
            40.0,
            vec![
                vals(&[(Pan, 0.04), (Tilt, 0.0)]),
                vals(&[(Pan, 0.0), (Tilt, 0.04)]),
                vals(&[(Pan, -0.04), (Tilt, 0.0)]),
                vals(&[(Pan, 0.0), (Tilt, -0.04)]),
            ],
        ),
    ];

    let cue = |number: f32, name: &str, fade: f32, lines: Vec<CueLine>| Cue {
        note: String::new(),
        number,
        name: name.into(),
        fade,
        delay: 0.0,
        trigger: Trigger::Go,
        lines,
    };
    let seq = |id, name: &str, cues: Vec<Cue>| Sequence {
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
    };
    use LineContent::{Phaser as Ph, Preset as P};
    show.sequences = vec![
        seq(
            1,
            "Main",
            vec![
                cue(
                    1.0,
                    "Open white",
                    2.0,
                    vec![
                        line(1, P(1)),
                        line(1, P(21)),
                        line(1, P(11)),
                        line(1, P(31)),
                        line(1, P(41)),
                    ],
                ),
                cue(
                    2.0,
                    "Red fan",
                    3.0,
                    vec![
                        line(1, P(1)),
                        line(1, P(22)),
                        line(1, P(12)),
                        line(1, P(31)),
                        line(1, P(42)),
                    ],
                ),
                cue(
                    3.0,
                    "Blue / magenta cross",
                    3.0,
                    vec![
                        line(1, P(1)),
                        line(2, P(23)),
                        line(3, P(25)),
                        line(1, P(13)),
                        line(1, P(31)),
                        line(1, P(42)),
                    ],
                ),
                cue(
                    4.0,
                    "Warm wash",
                    4.0,
                    vec![
                        line(1, P(2)),
                        line(1, P(27)),
                        line(1, P(11)),
                        line(1, P(31)),
                        line(1, P(41)),
                    ],
                ),
            ],
        ),
        seq(
            2,
            "Wave",
            vec![cue(
                1.0,
                "Amber wave",
                1.0,
                vec![line(1, P(26)), line(1, P(31)), line(1, Ph(1))],
            )],
        ),
        seq(
            3,
            "Moves",
            vec![
                cue(1.0, "Circle", 1.0, vec![line(1, Ph(3))]),
                cue(2.0, "Sway", 1.0, vec![line(1, Ph(2))]),
            ],
        ),
        Sequence {
            off_fade: 0.0,
            ..seq(
                4,
                "Strobe",
                vec![cue(
                    1.0,
                    "White strobe",
                    0.0,
                    vec![line(1, P(1)), line(1, P(21)), line(1, P(32))],
                )],
            )
        },
    ];
    let exec = |id, page, slot, assignment, fader, keys: Vec<KeyFunction>| Executor {
        id,
        page,
        slot,
        assignment,
        fader,
        keys,
    };
    use KeyFunction as K;
    show.executors = vec![
        exec(
            1,
            1,
            1,
            Assignment::Sequence(1),
            FaderFunction::Master,
            default_keys(),
        ),
        exec(
            2,
            1,
            2,
            Assignment::Sequence(2),
            FaderFunction::Master,
            default_keys(),
        ),
        exec(
            3,
            1,
            3,
            Assignment::Sequence(3),
            FaderFunction::Master,
            default_keys(),
        ),
        exec(
            4,
            1,
            4,
            Assignment::Sequence(4),
            FaderFunction::Master,
            vec![K::Flash, K::Temp, K::Off],
        ),
        exec(
            9,
            1,
            9,
            Assignment::GroupMaster(1),
            FaderFunction::Master,
            default_keys(),
        ),
        exec(
            10,
            1,
            10,
            Assignment::GrandMaster,
            FaderFunction::Master,
            default_keys(),
        ),
        exec(
            11,
            1,
            11,
            Assignment::FxSpeed,
            FaderFunction::Master,
            default_keys(),
        ),
    ];
    show
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::EngineState;

    #[test]
    fn default_show_is_ten_vipers() {
        let show = default_show();
        assert!(show.validate().is_empty(), "{:?}", show.validate());
        assert_eq!(show.fixtures.len(), 10);
        let last = show.fixtures.last().unwrap().patch.unwrap();
        assert_eq!((last.universe, last.address), (1, 298));
        let (_, mode) = show.fixture_mode(&show.fixtures[0]).unwrap();
        assert_eq!(mode.footprint, 33);
        assert_eq!(show.preset_at(4, 2).unwrap().name, "Red");
        assert_eq!(
            show.preset_at(4, 2)
                .unwrap()
                .global
                .keys()
                .next()
                .unwrap()
                .family(),
            PresetKind::Color
        );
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
        // Viper 1 Extended: 1 shutter, 2-3 dimmer 16 bit, 4-6 CMY.
        assert_eq!(u[0], 35, "shutter open");
        assert_eq!(&u[1..3], &[255, 255], "dimmer full");
        // Viper 10 starts at 298.
        assert_eq!(u[297 + 1], 255);
        st.go(&show, 1, 10.0).unwrap(); // Red fan
        let u = &crate::render(&show, &st, 20.0).universes[&1];
        assert_eq!(&u[3..6], &[0, 255, 255], "red = magenta + yellow");
        for seq in 2..=4 {
            st.go(&show, seq, 20.0).unwrap();
        }
        crate::render(&show, &st, 21.0);
    }
}
