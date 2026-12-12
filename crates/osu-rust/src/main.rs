use osu_beatmap::{OsuHitWindows, parse_file};
use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(path) = env::args().nth(1) else {
        eprintln!("usage: osu-rust <beatmap.osu>");
        return ExitCode::from(2);
    };

    match parse_file(&path) {
        Ok(beatmap) => {
            println!("osu file format v{}", beatmap.format_version);
            println!("Title: {}", beatmap.metadata.title);
            println!("Artist: {}", beatmap.metadata.artist);
            println!("Creator: {}", beatmap.metadata.creator);
            println!("Difficulty: {}", beatmap.metadata.version);
            println!("HitObjects: {}", beatmap.hit_objects.len());

            let windows = OsuHitWindows::for_difficulty(beatmap.difficulty.overall_difficulty);
            println!(
                "OD{} Great: {:.1}ms Ok: {:.1}ms Meh: {:.1}ms Miss: {:.1}ms",
                beatmap.difficulty.overall_difficulty,
                windows.great,
                windows.ok,
                windows.meh,
                windows.miss
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Failed to parse {path}: {error}");
            ExitCode::from(1)
        }
    }
}
