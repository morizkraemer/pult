//! Records what a show puts out, so a refactor can be checked for "same
//! output": `cargo run --release -p pult-core --example output_diff --
//! <show or autosave.json | sample | default> <out.jsonl> [resaved.json]`, once on the old code and once on
//! the new, then `scripts/output-diff.py old.jsonl new.jsonl`.
//!
//! Scenarios (each a few frames over time, DMX of every universe):
//! - `live`: an autosave's own programmer and running cues;
//! - `preset <id>`: every preset called on every fixture it fits;
//! - `seq <id>`: every sequence played cue by cue, mid-fade and after.

use pult_core::showfile::ShowStore;
use pult_core::*;
use std::io::Write;

fn main() {
    let mut args = std::env::args().skip(1);
    let input = args.next().expect("show or autosave file");
    let out = args.next().expect("output file");
    // Optional: write the show back as loaded (round trip check).
    let resave = args.next();
    // "sample" / "default": Pult's built-in shows.
    let bytes = match input.as_str() {
        "sample" => serde_json::to_vec(&pult_core::sample::sample_show()).unwrap(),
        "default" => serde_json::to_vec(&pult_core::sample::default_show()).unwrap(),
        _ => std::fs::read(&input).expect("read show"),
    };
    let is_autosave = serde_json::from_slice::<serde_json::Value>(&bytes)
        .map(|v| v.get("state").is_some())
        .unwrap_or(false);
    // Load the way pultd does (migrations, sanitize, cooking).
    let dir = std::env::temp_dir().join(format!("pult-output-diff-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (show, live) = if is_autosave {
        std::fs::write(dir.join("autosave.json"), &bytes).unwrap();
        let a = ShowStore::new(&dir)
            .read_autosave()
            .expect("load autosave")
            .expect("autosave");
        if let Some(path) = &resave {
            std::fs::write(path, serde_json::to_vec(&a).unwrap()).unwrap();
        }
        (a.show, Some((a.state, a.clock)))
    } else {
        let mut show = pult_core::showfile::parse_show_file(&bytes).expect("parse show");
        show.sanitize();
        show.tidy_cues();
        show.refresh_cooked();
        if let Some(path) = &resave {
            std::fs::write(path, serde_json::to_vec(&show).unwrap()).unwrap();
        }
        (show, None)
    };
    let _ = std::fs::remove_dir_all(&dir);
    let mut w = std::io::BufWriter::new(std::fs::File::create(&out).unwrap());
    let frame = |w: &mut dyn Write, name: &str, st: &EngineState, t: f64| {
        let f = render(&show, st, t);
        let mut line = format!("{{\"s\":{name:?},\"t\":{t:.3},\"u\":{{");
        for (i, (u, data)) in f.universes.iter().enumerate() {
            if i > 0 {
                line.push(',');
            }
            line.push_str(&format!("\"{u}\":\""));
            for b in data.iter() {
                line.push_str(&format!("{b:02x}"));
            }
            line.push('"');
        }
        line.push_str("}}\n");
        w.write_all(line.as_bytes()).unwrap();
    };
    if let Some((st, clock)) = &live {
        for k in 0..24 {
            frame(&mut w, "live", st, clock + k as f64 * 0.25);
        }
    }
    let all: Vec<FixtureId> = show.units().map(|u| u.id).collect();
    for p in &show.presets {
        let fits: Vec<FixtureId> = all
            .iter()
            .copied()
            .filter(|f| f.cell == 0 && p.fits(&show, &[*f]))
            .collect();
        if fits.is_empty() {
            continue;
        }
        let mut st = EngineState::default();
        st.select(fits);
        if st.apply_preset_at(&show, p.id, 100.0).is_err() {
            continue;
        }
        let name = format!("preset {} {}", p.address(), p.name);
        for k in 0..20 {
            frame(&mut w, &name, &st, 100.0 + k as f64 * 0.21);
        }
    }
    for s in &show.sequences {
        let mut st = EngineState::default();
        let mut t = 1000.0;
        let name = format!("seq {} {}", s.id, s.name);
        for c in 0..s.cues.len() {
            if st.go(&show, s.id, t).is_err() {
                break;
            }
            for dt in [0.05, 0.4, 1.1, 2.5, 6.0] {
                frame(&mut w, &format!("{name} go{}", c + 1), &st, t + dt);
            }
            t += 8.0;
        }
        st.off(&show, s.id, t);
        for dt in [0.3, 1.0, 5.0] {
            frame(&mut w, &format!("{name} off"), &st, t + dt);
        }
    }
    w.flush().unwrap();
}
