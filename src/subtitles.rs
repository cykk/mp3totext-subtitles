use std::{error::Error, fmt::Write};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub struct Cue<'a> {
    pub id: &'a str,
    pub start: u64,
    pub end: u64,
    pub text: Vec<&'a str>,
}

fn timestamp_ms(input: &str) -> Option<u64> {
    let (hours, rest) = input.split_once(':')?;
    let (minutes, rest) = rest.split_once(':')?;
    let (seconds, millis) = rest.split_once(',')?;
    if hours.len() < 2
        || minutes.len() != 2
        || seconds.len() != 2
        || millis.len() != 3
        || ![hours, minutes, seconds, millis]
            .iter()
            .all(|part| part.bytes().all(|byte| byte.is_ascii_digit()))
    {
        return None;
    }
    let hours = hours.parse::<u64>().ok()?;
    let minutes = minutes.parse::<u64>().ok()?;
    let seconds = seconds.parse::<u64>().ok()?;
    let millis = millis.parse::<u64>().ok()?;
    if minutes >= 60 || seconds >= 60 {
        return None;
    }
    hours
        .checked_mul(3_600_000)?
        .checked_add(minutes * 60_000 + seconds * 1_000 + millis)
}

pub fn parse_srt(input: &str) -> Result<Vec<Cue<'_>>> {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let mut lines = input.lines().enumerate().peekable();
    let mut cues: Vec<Cue<'_>> = Vec::new();
    while let Some((line, id)) = lines.next() {
        let id = id.trim();
        if id.is_empty() {
            continue;
        }
        if !id.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(format!("line {}: expected a numeric cue identifier", line + 1).into());
        }
        let (_, timing) = lines
            .next()
            .ok_or_else(|| format!("cue {id}: missing timestamp line"))?;
        let (start, end) = timing
            .split_once("-->")
            .ok_or_else(|| format!("cue {id}: expected a timestamp range separated by -->"))?;
        let start = timestamp_ms(start.trim())
            .ok_or_else(|| format!("cue {id}: invalid start timestamp {}", start.trim()))?;
        let end = timestamp_ms(end.trim())
            .ok_or_else(|| format!("cue {id}: invalid end timestamp {}", end.trim()))?;
        if end < start {
            return Err(format!("cue {id}: end timestamp precedes start timestamp").into());
        }
        if cues.last().is_some_and(|previous| start < previous.start) {
            return Err(format!("cue {id}: start timestamp precedes the previous cue").into());
        }
        let mut text = Vec::new();
        while let Some((_, content)) = lines.next_if(|(_, content)| !content.trim().is_empty()) {
            text.push(content);
        }
        if text.is_empty() {
            return Err(format!("cue {id}: missing subtitle text").into());
        }
        cues.push(Cue {
            id,
            start,
            end,
            text,
        });
    }
    if cues.is_empty() {
        return Err("no subtitle cues found".into());
    }
    Ok(cues)
}

pub fn shift(cues: &mut [Cue<'_>], offset: i64) -> Result<()> {
    for cue in cues {
        let adjust = |time: u64| {
            time.checked_add_signed(offset).ok_or_else(|| {
                format!(
                    "cue {}: offset would move a timestamp outside the supported range",
                    cue.id
                )
            })
        };
        cue.start = adjust(cue.start)?;
        cue.end = adjust(cue.end)?;
    }
    Ok(())
}

fn timecode(ms: u64, separator: char) -> String {
    let hours = ms / 3_600_000;
    let minutes = ms / 60_000 % 60;
    let seconds = ms / 1_000 % 60;
    let fraction = ms % 1_000;
    format!("{hours:02}:{minutes:02}:{seconds:02}{separator}{fraction:03}")
}

pub fn render_srt(cues: &[Cue<'_>]) -> String {
    let mut output = String::new();
    for cue in cues {
        let _ = writeln!(
            output,
            "{}\n{} --> {}\n{}\n",
            cue.id,
            timecode(cue.start, ','),
            timecode(cue.end, ','),
            cue.text.join("\n")
        );
    }
    output
}

pub fn render_vtt(cues: &[Cue<'_>]) -> Result<String> {
    let mut output = String::from("WEBVTT\n\n");
    for cue in cues {
        if cue.start == cue.end {
            return Err(format!("cue {}: WebVTT requires a positive cue duration", cue.id).into());
        }
        let _ = writeln!(
            output,
            "{} --> {}",
            timecode(cue.start, '.'),
            timecode(cue.end, '.')
        );
        for line in &cue.text {
            // Encode the subtitle as WebVTT cue text so markup and literal arrows remain text.
            for ch in line.chars() {
                match ch {
                    '&' => output.push_str("&amp;"),
                    '<' => output.push_str("&lt;"),
                    '>' => output.push_str("&gt;"),
                    _ => output.push(ch),
                }
            }
            output.push('\n');
        }
        output.push('\n');
    }
    Ok(output)
}
