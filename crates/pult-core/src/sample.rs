//! A small sample show for tests and first runs. Deliberately *not* the real
//! venue patch: a few generic fixtures on universe 1.

use crate::attribute::{Attribute::*, PresetKind};
use crate::model::*;
use std::collections::BTreeMap;

fn ch(attribute: crate::Attribute, offset: u16) -> ChannelDef {
    ChannelDef {
        attribute,
        offset,
        fine: None,
        default: 0.0,
    }
}

fn vals(pairs: &[(crate::Attribute, f32)]) -> AttributeValues {
    pairs.iter().cloned().collect()
}

fn fixture(id: FixtureId, name: &str, ty: &str, mode: &str, address: u16) -> Fixture {
    Fixture {
        id,
        name: name.into(),
        fixture_type: ty.into(),
        mode: mode.into(),
        patch: Some(DmxAddress {
            universe: 1,
            address,
        }),
        position: None,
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
                    },
                    ChannelDef {
                        attribute: Tilt,
                        offset: 2,
                        fine: Some(3),
                        default: 0.5,
                    },
                    ch(Dimmer, 4),
                    ChannelDef {
                        attribute: Shutter,
                        offset: 5,
                        fine: None,
                        default: 1.0,
                    },
                    ch(ColorR, 6),
                    ch(ColorG, 7),
                    ch(ColorB, 8),
                    ChannelDef {
                        attribute: Zoom,
                        offset: 9,
                        fine: None,
                        default: 0.5,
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
            fixtures: vec![11, 12, 13, 14],
        },
        Group {
            id: 2,
            name: "Spots".into(),
            fixtures: vec![31, 32],
        },
        Group {
            id: 3,
            name: "Washes".into(),
            fixtures: vec![21, 22],
        },
        Group {
            id: 4,
            name: "Dimmers".into(),
            fixtures: vec![1, 2],
        },
        Group {
            id: 5,
            name: "All".into(),
            fixtures: vec![1, 2, 11, 12, 13, 14, 21, 22, 31, 32],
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
            cues: vec![
                Cue {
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
            cues: vec![
                Cue {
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
        cues: vec![Cue {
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
