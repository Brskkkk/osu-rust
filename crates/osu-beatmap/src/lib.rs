use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct BeatmapDifficulty {
    pub approach_rate: f64,
    pub circle_size: f64,
    pub drain_rate: f64,
    pub overall_difficulty: f64,
    pub slider_multiplier: f64,
    pub slider_tick_rate: f64,
}

impl Default for BeatmapDifficulty {
    fn default() -> Self {
        Self {
            approach_rate: 5.0,
            circle_size: 5.0,
            drain_rate: 5.0,
            overall_difficulty: 5.0,
            slider_multiplier: 1.4,
            slider_tick_rate: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum HitObjectKind {
    Circle,
    Slider,
    Spinner,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HitObject {
    pub kind: HitObjectKind,
    pub start_time: f64,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct BeatmapMetadata {
    pub title: String,
    pub title_unicode: String,
    pub artist: String,
    pub artist_unicode: String,
    pub creator: String,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Beatmap {
    pub format_version: u32,
    pub metadata: BeatmapMetadata,
    pub difficulty: BeatmapDifficulty,
    pub hit_objects: Vec<HitObject>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ParseError {}

fn parse_f64(value: &str, line: usize) -> Result<f64, ParseError> {
    value.trim().parse::<f64>().map_err(|_| ParseError {
        line,
        message: format!("invalid number: {value}"),
    })
}

fn set_metadata(metadata: &mut BeatmapMetadata, key: &str, value: &str) {
    match key {
        "Title" => metadata.title = value.to_owned(),
        "TitleUnicode" => metadata.title_unicode = value.to_owned(),
        "Artist" => metadata.artist = value.to_owned(),
        "ArtistUnicode" => metadata.artist_unicode = value.to_owned(),
        "Creator" => metadata.creator = value.to_owned(),
        "Version" => metadata.version = value.to_owned(),
        _ => {}
    }
}

fn set_difficulty(
    difficulty: &mut BeatmapDifficulty,
    key: &str,
    value: &str,
    line: usize,
) -> Result<(), ParseError> {
    let parsed = parse_f64(value, line)?;
    match key {
        "ApproachRate" => difficulty.approach_rate = parsed.clamp(0.0, 10.0),
        "CircleSize" => difficulty.circle_size = parsed.clamp(0.0, 10.0),
        "HPDrainRate" => difficulty.drain_rate = parsed.clamp(0.0, 10.0),
        "OverallDifficulty" => difficulty.overall_difficulty = parsed.clamp(0.0, 10.0),
        "SliderMultiplier" => difficulty.slider_multiplier = parsed.clamp(0.4, 3.6),
        "SliderTickRate" => difficulty.slider_tick_rate = parsed.clamp(0.5, 8.0),
        _ => {}
    }
    Ok(())
}

pub fn parse(input: &str) -> Result<Beatmap, ParseError> {
    let mut format_version = 0;
    let mut section = "";
    let mut metadata = BeatmapMetadata::default();
    let mut difficulty = BeatmapDifficulty::default();
    let mut hit_objects = Vec::new();

    for (index, raw_line) in input.lines().enumerate() {
        let line_number = index + 1;
        let line = raw_line.trim_end_matches('\r').trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }

        if line.starts_with("osu file format v") {
            format_version = line["osu file format v".len()..]
                .trim()
                .parse()
                .unwrap_or(0);
            continue;
        }

        if line.starts_with('[') && line.ends_with(']') {
            section = &line[1..line.len() - 1];
            continue;
        }

        match section {
            "Metadata" => {
                if let Some((key, value)) = line.split_once(':') {
                    set_metadata(&mut metadata, key.trim(), value.trim());
                }
            }
            "Difficulty" => {
                if let Some((key, value)) = line.split_once(':') {
                    set_difficulty(&mut difficulty, key.trim(), value.trim(), line_number)?;
                }
            }
            "HitObjects" => {
                let fields: Vec<&str> = line.split(',').map(str::trim).collect();
                if fields.len() < 3 {
                    return Err(ParseError {
                        line: line_number,
                        message: "hit object requires at least x,y,time".to_owned(),
                    });
                }
                let x = parse_f64(fields[0], line_number)?;
                let y = parse_f64(fields[1], line_number)?;
                let start_time = parse_f64(fields[2], line_number)?;
                let flags = fields
                    .get(3)
                    .and_then(|v| v.parse::<u32>().ok())
                    .unwrap_or(0);
                let kind = if flags & 8 != 0 {
                    HitObjectKind::Spinner
                } else if flags & 2 != 0 {
                    HitObjectKind::Slider
                } else {
                    HitObjectKind::Circle
                };
                hit_objects.push(HitObject {
                    kind,
                    start_time,
                    x,
                    y,
                });
            }
            _ => {}
        }
    }

    hit_objects.sort_by(|a, b| a.start_time.total_cmp(&b.start_time));

    Ok(Beatmap {
        format_version,
        metadata,
        difficulty,
        hit_objects,
    })
}

pub fn parse_file(path: impl AsRef<Path>) -> Result<Beatmap, Box<dyn std::error::Error>> {
    let input = fs::read_to_string(path)?;
    Ok(parse(&input)?)
}

pub fn difficulty_range(difficulty: f64, min: f64, mid: f64, max: f64) -> f64 {
    let difficulty = difficulty.clamp(0.0, 10.0);
    if difficulty > 5.0 {
        mid + (max - mid) * ((difficulty - 5.0) / 5.0)
    } else if difficulty < 5.0 {
        mid + (mid - min) * ((difficulty - 5.0) / 5.0)
    } else {
        mid
    }
}

pub type Lane = u8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Judgement {
    Great,
    Ok,
    Meh,
    Miss,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GameEngineConfig {
    pub overall_difficulty: f64,
    pub lane_count: u8,
}

impl Default for GameEngineConfig {
    fn default() -> Self {
        Self {
            overall_difficulty: 5.0,
            lane_count: 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JudgementResult {
    pub judgement: Judgement,
    pub offset_ms: f64,
}

pub fn judge_hit(windows: OsuHitWindows, offset_ms: f64) -> JudgementResult {
    let absolute = offset_ms.abs();
    let judgement = if absolute <= windows.great {
        Judgement::Great
    } else if absolute <= windows.ok {
        Judgement::Ok
    } else if absolute <= windows.meh {
        Judgement::Meh
    } else {
        Judgement::Miss
    };

    JudgementResult {
        judgement,
        offset_ms,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScoreState {
    pub score: u64,
    pub combo: u32,
    pub max_combo: u32,
    pub great_count: u32,
    pub ok_count: u32,
    pub meh_count: u32,
    pub miss_count: u32,
}

impl Default for ScoreState {
    fn default() -> Self {
        Self {
            score: 0,
            combo: 0,
            max_combo: 0,
            great_count: 0,
            ok_count: 0,
            meh_count: 0,
            miss_count: 0,
        }
    }
}

impl ScoreState {
    pub fn apply(&mut self, judgement: Judgement) {
        match judgement {
            Judgement::Great => {
                self.great_count += 1;
                self.combo += 1;
                self.score = self.score.saturating_add(300);
            }
            Judgement::Ok => {
                self.ok_count += 1;
                self.combo += 1;
                self.score = self.score.saturating_add(100);
            }
            Judgement::Meh => {
                self.meh_count += 1;
                self.combo += 1;
                self.score = self.score.saturating_add(50);
            }
            Judgement::Miss => {
                self.miss_count += 1;
                self.combo = 0;
            }
        }
        self.max_combo = self.max_combo.max(self.combo);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MobileLaneLayout {
    pub lane_count: u8,
    pub bar_layout: bool,
}

pub fn mobile_lane_layout(lane_count: u8) -> MobileLaneLayout {
    MobileLaneLayout {
        lane_count,
        bar_layout: lane_count == 4,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OsuHitWindows {
    pub great: f64,
    pub ok: f64,
    pub meh: f64,
    pub miss: f64,
}

impl OsuHitWindows {
    pub fn for_difficulty(difficulty: f64) -> Self {
        let difficulty = difficulty.clamp(0.0, 10.0);
        Self {
            great: (difficulty_range(difficulty, 80.0, 50.0, 20.0)).floor() - 0.5,
            ok: (difficulty_range(difficulty, 140.0, 100.0, 60.0)).floor() - 0.5,
            meh: (difficulty_range(difficulty, 200.0, 150.0, 100.0)).floor() - 0.5,
            miss: 400.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_legacy_sections_and_clamps_difficulty() {
        let beatmap = parse("[General]\nosu file format v14\n\n[Metadata]\nTitle:Test\nArtist:Example\n[Difficulty]\nOverallDifficulty:12\nHitObjects\n").unwrap();
        assert_eq!(beatmap.format_version, 14);
        assert_eq!(beatmap.metadata.title, "Test");
        assert_eq!(beatmap.metadata.artist, "Example");
        assert_eq!(beatmap.difficulty.overall_difficulty, 10.0);
    }

    #[test]
    fn parses_sortable_hit_objects() {
        let beatmap =
            parse("[HitObjects]\n100,200,500,1,0,0:0:0:0:\n300,400,100,1,0,0:0:0:0:\n").unwrap();
        assert_eq!(beatmap.hit_objects.len(), 2);
        assert_eq!(beatmap.hit_objects[0].start_time, 100.0);
        assert_eq!(beatmap.hit_objects[1].start_time, 500.0);
    }

    #[test]
    fn hit_windows_match_original_formula() {
        assert_eq!(OsuHitWindows::for_difficulty(5.0).great, 49.5);
        assert_eq!(OsuHitWindows::for_difficulty(0.0).great, 79.5);
        assert_eq!(OsuHitWindows::for_difficulty(10.0).great, 19.5);
        assert_eq!(OsuHitWindows::for_difficulty(5.0).miss, 400.0);
    }

    #[test]
    fn judges_and_scores_hits() {
        let windows = OsuHitWindows::for_difficulty(5.0);
        let mut score = ScoreState::default();

        score.apply(judge_hit(windows, 10.0).judgement);
        score.apply(judge_hit(windows, 70.0).judgement);
        score.apply(judge_hit(windows, 450.0).judgement);

        assert_eq!(score.great_count, 1);
        assert_eq!(score.ok_count, 1);
        assert_eq!(score.miss_count, 1);
        assert_eq!(score.max_combo, 2);
        assert_eq!(score.score, 400);
    }

    #[test]
    fn four_key_mobile_layout_uses_continuous_bars() {
        assert!(mobile_lane_layout(4).bar_layout);
        assert!(!mobile_lane_layout(7).bar_layout);
    }
}
