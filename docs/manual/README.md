# Pult user manual

Pult is a lighting console in the spirit of grandMA3: a Rust engine (`pultd`)
that sends Art-Net and sACN, and a touch UI in the browser. It works with any
MIDI or HID controller, or on its own on a touchscreen.

The manual follows the order of the grandMA3 manual, so an MA3 user can look
in the same place. Every chapter has **Differs from MA3** notes where Pult does
something its own way, and **Not built yet** notes for MA3 features Pult does
not have.

| # | Chapter | What is in it |
|---|---------|---------------|
| 1 | [Getting started](01-getting-started.md) | Install, start, output, shows, backup, autosave |
| 2 | [Views and windows](02-views-and-windows.md) | Screens, the grid, windows, views, Menu, command line, encoder bar, calculator, keyboard, Swipey |
| 3 | [Patch](03-patch.md) | Fixture library, patching, cells, DMX curves |
| 4 | [Selection and the programmer](04-selection-and-programmer.md) | Fixtures, groups, values, Clear, MAtricks, selection grid, layout view, encoder bar, colour picker, Highlight, Blind |
| 5 | [Presets](05-presets.md) | Preset pools, Store, Update, preset modes S/G/U, Store Default |
| 6 | [Phasers](06-phasers.md) | Programmer steps, phaser editor, speed, phase, shapes, Stomp |
| 7 | [Cues and sequences](07-cues-and-sequences.md) | Store, Store options, tracking, cue timing (0/5), Edit Cue, Sequence sheet, tracking sheet, recipes, selected sequence, MIB |
| 8 | [Executors and pages](08-executors-and-pages.md) | Assign, executor settings, keys and faders, button executors, pages, Fix, priority, exclusive groups, off fade |
| 9 | [Masters](09-masters.md) | Grand master, group masters, speed masters 3.1-3.16, rate |
| 10 | [Controllers](10-controllers.md) | MIDI, HID (Traktor F1), DMX in, gamepads, Input mapping, controller ring |
| 11 | [Command line reference](11-command-line.md) | Every keyword, syntax and examples; macros |
| 12 | [How do I…](12-how-do-i.md) | Task recipes for common questions |

## Conventions

- `Store Cue 3` is something you type on the command line (or press as keys).
- **Store** in bold is a key or button on screen.
- *Sequence sheet* in italics is a window you can place in a view.
- Values are in percent (0-100) unless a unit is given. Times are in seconds.

## Keeping the manual true

The manual describes what is on `main`. A change that adds or alters a
feature updates its chapter in the same commit, and a new MA3 difference gets
a **Differs from MA3** note. Open bugs live in `docs/BUGS.md`, not here.
A nightly check also reads the commits on `main` since the one named in
`docs/manual/LAST_CHECKED` and fills in anything that was missed.
