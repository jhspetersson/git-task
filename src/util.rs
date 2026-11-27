use std::env::VarError;
use std::fs::File;
use std::io::{IsTerminal, Read, Write};
use std::iter::Iterator;
use std::process::Command;

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use nu_ansi_term::{Color, Style};
use nu_ansi_term::Color::{Black, Blue, Cyan, DarkGray, Default, Fixed, Green, LightBlue, LightCyan, LightGray, LightGreen, LightMagenta, LightPurple, LightRed, LightYellow, Magenta, Purple, Red, White, Yellow};

pub trait ExpandRange {
    fn expand_range(self) -> impl Iterator<Item = String>;
}

impl<I> ExpandRange for I
where
    I: Iterator<Item = String>
{
    fn expand_range(self) -> impl Iterator<Item = String> {
        self.flat_map(|s| {
            if let Some((start, end)) = s.split_once("..") {
                if let (Ok(start_num), Ok(end_num)) = (start.trim().parse::<u64>(), end.trim().parse::<u64>()) {
                    return if start_num <= end_num {
                        (start_num..=end_num).map(|n| n.to_string()).collect::<Vec<_>>()
                    } else {
                        (end_num..=start_num).rev().map(|n| n.to_string()).collect::<Vec<_>>()
                    };
                }
            }
            vec![s]
        })
    }
}

pub fn parse_ids(ids: String) -> Vec<String> {
    ids
        .split(",")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .expand_range()
        .collect::<Vec<_>>()
}

pub fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

pub fn str_to_color(color: &str, style: &Option<String>) -> Style {
    let color = match color.to_lowercase().as_str() {
        "black" => Black,
        "darkgray" | "darkgrey" => DarkGray,
        "red" => Red,
        "lightred" => LightRed,
        "green" => Green,
        "lightgreen" => LightGreen,
        "yellow" => Yellow,
        "lightyellow" => LightYellow,
        "blue" => Blue,
        "lightblue" => LightBlue,
        "purple" => Purple,
        "lightpurple" => LightPurple,
        "magenta" => Magenta,
        "lightmagenta" => LightMagenta,
        "cyan" => Cyan,
        "lightcyan" => LightCyan,
        "white" => White,
        "lightgray" | "lightgrey" => LightGray,
        s => match s.len() <= 3 {
            true => match s.parse::<u8>() {
                Ok(n) => Fixed(n),
                _ => Default
            },
            false => {
                match str_to_rgb(s) {
                    Some(rgb) => rgb,
                    _ => Default
                }
            }
        }
    };

    match style {
        Some(s) => {
            let mut color = color.normal();
            let values = s.split(",").collect::<Vec<&str>>();
            for value in values {
                match value {
                    "bold" => color = color.bold(),
                    "dimmed" => color = color.dimmed(),
                    "italic" => color = color.italic(),
                    "strikethrough" => color = color.strikethrough(),
                    "underline" => color = color.underline(),
                    _ => {}
                }
            }
            color
        },
        None => color.normal()
    }
}

fn str_to_rgb(color: &str) -> Option<Color> {
    let color = color.trim_start_matches('#');

    // Byte slicing below is only safe on ASCII; a six-byte string of multi-byte
    // characters (e.g. "€€") would otherwise panic on a char boundary.
    if color.len() != 6 || !color.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }

    let r = u8::from_str_radix(&color[0..2], 16).ok()?;
    let g = u8::from_str_radix(&color[2..4], 16).ok()?;
    let b = u8::from_str_radix(&color[4..6], 16).ok()?;

    Some(Color::Rgb(r, g, b))
}

pub fn color_str_to_rgb_str(color: &str) -> String {
    let color = color.trim_start_matches('#').to_lowercase();
    let color = match color.as_str() {
        "black" => "000000",
        "darkgray" | "darkgrey" => "808080",
        "red" => "800000",
        "lightred" => "ff0000",
        "green" => "008000",
        "lightgreen" => "00ff00",
        "yellow" => "808000",
        "lightyellow" => "ffff00",
        "blue" => "000080",
        "lightblue" => "0000ff",
        "purple" => "800080",
        "lightpurple" => "ff00ff",
        "magenta" => "800080",
        "lightmagenta" => "ff00ff",
        "cyan" => "008080",
        "lightcyan" => "00ffff",
        "white" | "default" => "c0c0c0",
        "lightgray" | "lightgrey" => "ffffff",
        s => match s.len() <= 3 {
            true => match s.parse::<u8>() {
                Ok(n) => fixed_to_rgb_str(n),
                _ => "000000"
            },
            false => {
                match str_to_rgb(s) {
                    Some(_) => s,
                    _ => "000000"
                }
            }
        }
    };

    color.to_string()
}

fn fixed_to_rgb_str(color: u8) -> &'static str {
    match color {
        0 => "000000",
        1 => "800000",
        2 => "008000",
        3 => "808000",
        4 => "000080",
        5 => "800080",
        6 => "008080",
        7 => "c0c0c0",
        8 => "808080",
        9 => "ff0000",
        10 => "00ff00",
        11 => "ffff00",
        12 => "0000ff",
        13 => "ff00ff",
        14 => "00ffff",
        15 => "ffffff",
        16 => "000000",
        17 => "00005f",
        18 => "000087",
        19 => "0000af",
        20 => "0000d7",
        21 => "0000ff",
        22 => "005f00",
        23 => "005f5f",
        24 => "005f87",
        25 => "005faf",
        26 => "005fd7",
        27 => "005fff",
        28 => "008700",
        29 => "00875f",
        30 => "008787",
        31 => "0087af",
        32 => "0087d7",
        33 => "0087ff",
        34 => "00af00",
        35 => "00af5f",
        36 => "00af87",
        37 => "00afaf",
        38 => "00afd7",
        39 => "00afff",
        40 => "00d700",
        41 => "00d75f",
        42 => "00d787",
        43 => "00d7af",
        44 => "00d7d7",
        45 => "00d7ff",
        46 => "00ff00",
        47 => "00ff5f",
        48 => "00ff87",
        49 => "00ffaf",
        50 => "00ffd7",
        51 => "00ffff",
        52 => "5f0000",
        53 => "5f005f",
        54 => "5f0087",
        55 => "5f00af",
        56 => "5f00d7",
        57 => "5f00ff",
        58 => "5f5f00",
        59 => "5f5f5f",
        60 => "5f5f87",
        61 => "5f5faf",
        62 => "5f5fd7",
        63 => "5f5fff",
        64 => "5f8700",
        65 => "5f875f",
        66 => "5f8787",
        67 => "5f87af",
        68 => "5f87d7",
        69 => "5f87ff",
        70 => "5faf00",
        71 => "5faf5f",
        72 => "5faf87",
        73 => "5fafaf",
        74 => "5fafd7",
        75 => "5fafff",
        76 => "5fd700",
        77 => "5fd75f",
        78 => "5fd787",
        79 => "5fd7af",
        80 => "5fd7d7",
        81 => "5fd7ff",
        82 => "5fff00",
        83 => "5fff5f",
        84 => "5fff87",
        85 => "5fffaf",
        86 => "5fffd7",
        87 => "5fffff",
        88 => "870000",
        89 => "87005f",
        90 => "870087",
        91 => "8700af",
        92 => "8700d7",
        93 => "8700ff",
        94 => "875f00",
        95 => "875f5f",
        96 => "875f87",
        97 => "875faf",
        98 => "875fd7",
        99 => "875fff",
        100 => "878700",
        101 => "87875f",
        102 => "878787",
        103 => "8787af",
        104 => "8787d7",
        105 => "8787ff",
        106 => "87af00",
        107 => "87af5f",
        108 => "87af87",
        109 => "87afaf",
        110 => "87afd7",
        111 => "87afff",
        112 => "87d700",
        113 => "87d75f",
        114 => "87d787",
        115 => "87d7af",
        116 => "87d7d7",
        117 => "87d7ff",
        118 => "87ff00",
        119 => "87ff5f",
        120 => "87ff87",
        121 => "87ffaf",
        122 => "87ffd7",
        123 => "87ffff",
        124 => "af0000",
        125 => "af005f",
        126 => "af0087",
        127 => "af00af",
        128 => "af00d7",
        129 => "af00ff",
        130 => "af5f00",
        131 => "af5f5f",
        132 => "af5f87",
        133 => "af5faf",
        134 => "af5fd7",
        135 => "af5fff",
        136 => "af8700",
        137 => "af875f",
        138 => "af8787",
        139 => "af87af",
        140 => "af87d7",
        141 => "af87ff",
        142 => "afaf00",
        143 => "afaf5f",
        144 => "afaf87",
        145 => "afafaf",
        146 => "afafd7",
        147 => "afafff",
        148 => "afd700",
        149 => "afd75f",
        150 => "afd787",
        151 => "afd7af",
        152 => "afd7d7",
        153 => "afd7ff",
        154 => "afff00",
        155 => "afff5f",
        156 => "afff87",
        157 => "afffaf",
        158 => "afffd7",
        159 => "afffff",
        160 => "d70000",
        161 => "d7005f",
        162 => "d70087",
        163 => "d700af",
        164 => "d700d7",
        165 => "d700ff",
        166 => "d75f00",
        167 => "d75f5f",
        168 => "d75f87",
        169 => "d75faf",
        170 => "d75fd7",
        171 => "d75fff",
        172 => "d78700",
        173 => "d7875f",
        174 => "d78787",
        175 => "d787af",
        176 => "d787d7",
        177 => "d787ff",
        178 => "d7af00",
        179 => "d7af5f",
        180 => "d7af87",
        181 => "d7afaf",
        182 => "d7afd7",
        183 => "d7afff",
        184 => "d7d700",
        185 => "d7d75f",
        186 => "d7d787",
        187 => "d7d7af",
        188 => "d7d7d7",
        189 => "d7d7ff",
        190 => "d7ff00",
        191 => "d7ff5f",
        192 => "d7ff87",
        193 => "d7ffaf",
        194 => "d7ffd7",
        195 => "d7ffff",
        196 => "ff0000",
        197 => "ff005f",
        198 => "ff0087",
        199 => "ff00af",
        200 => "ff00d7",
        201 => "ff00ff",
        202 => "ff5f00",
        203 => "ff5f5f",
        204 => "ff5f87",
        205 => "ff5faf",
        206 => "ff5fd7",
        207 => "ff5fff",
        208 => "ff8700",
        209 => "ff875f",
        210 => "ff8787",
        211 => "ff87af",
        212 => "ff87d7",
        213 => "ff87ff",
        214 => "ffaf00",
        215 => "ffaf5f",
        216 => "ffaf87",
        217 => "ffafaf",
        218 => "ffafd7",
        219 => "ffafff",
        220 => "ffd700",
        221 => "ffd75f",
        222 => "ffd787",
        223 => "ffd7af",
        224 => "ffd7d7",
        225 => "ffd7ff",
        226 => "ffff00",
        227 => "ffff5f",
        228 => "ffff87",
        229 => "ffffaf",
        230 => "ffffd7",
        231 => "ffffff",
        232 => "080808",
        233 => "121212",
        234 => "1c1c1c",
        235 => "262626",
        236 => "303030",
        237 => "3a3a3a",
        238 => "444444",
        239 => "4e4e4e",
        240 => "585858",
        241 => "626262",
        242 => "6c6c6c",
        243 => "767676",
        244 => "808080",
        245 => "8a8a8a",
        246 => "949494",
        247 => "9e9e9e",
        248 => "a8a8a8",
        249 => "b2b2b2",
        250 => "bcbcbc",
        251 => "c6c6c6",
        252 => "d0d0d0",
        253 => "dadada",
        254 => "e4e4e4",
        255 => "eeeeee",
    }
}

pub fn colorize_string(s: &str, color: Color, no_color: bool) -> String {
    if no_color { s.to_string() } else { color.paint(s).to_string() }
}

pub fn format_datetime(seconds: u64) -> String {
    if seconds == 0 {
        return String::new();
    }

    match i64::try_from(seconds).ok().and_then(|seconds| Timestamp::from_second(seconds).ok()) {
        Some(timestamp) => timestamp.to_zoned_datetime(TimeZone::system()).strftime("%Y-%m-%d %H:%M").to_string(),
        None => String::new(),
    }
}

pub fn parse_date(date: Option<String>) -> Option<Date> {
    date.and_then(|date| Date::strptime("%Y-%m-%d", &date).ok())
}

pub fn parse_bool(value: &str) -> Result<bool, String> {
    match value.to_lowercase().as_str() {
        "true" | "y" | "1" => Ok(true),
        "false" | "n" | "0" => Ok(false),
        _ => Err(format!("Invalid bool value: {value}")),
    }
}

pub fn parse_datetime_to_seconds(datetime: String) -> String {
    match datetime.parse::<Timestamp>() {
        Ok(timestamp) => timestamp.as_second().to_string(),
        Err(_) => {
            eprintln!("WARNING: could not parse datetime '{datetime}'");
            String::new()
        }
    }
}

pub fn read_from_pipe() -> Option<String> {
    let mut buf = String::new();
    match std::io::stdin().is_terminal() {
        false => {
            std::io::stdin().read_to_string(&mut buf).ok()?;
            Some(buf)
        },
        true => None
    }
}

pub fn get_text_from_editor(text: Option<&String>) -> Option<String> {
    let tmp_file = match tempfile::Builder::new().prefix("git-task").suffix(".txt").disable_cleanup(true).tempfile() {
        Ok(tmp_file) => tmp_file,
        Err(_) => return None,
    };
    let result = edit_file(tmp_file.path(), text);
    let _ = tmp_file.close();
    result
}

fn edit_file(path: &std::path::Path, text: Option<&String>) -> Option<String> {
    let mut file = File::create(path).ok()?;

    if let Some(text) = text {
        write!(file, "{}", text).ok()?;
    }
    drop(file);

    let editor = std::env::var("GIT_EDITOR")
        .or_else(|_| gittask::get_config_value("core.editor"))
        .or_else(|_| std::env::var("VISUAL"))
        .or_else(|_| std::env::var("EDITOR"))
        .or_else(|_| Ok::<String, VarError>("vi".to_string()))
        .unwrap();

    let (program, args) = split_command(&editor)?;

    #[allow(unused_mut)]
    let mut status = Command::new(program)
        .args(args)
        .arg(path.to_str()?)
        .status();

    #[cfg(windows)]
    if status.is_err() {
        eprintln!("Failed to launch editor '{editor}', falling back to notepad.");
        status = Command::new("notepad")
            .arg(path.to_str()?)
            .status();
    }

    match status {
        Ok(s) if !s.success() => {
            eprintln!("Editor exited with a non-zero status. Changes might not be saved.");
            return None;
        },
        Err(_) => {
            eprintln!("Failed to launch editor.");
            return None;
        },
        _ => {}
    }

    let mut file = File::open(path).ok()?;
    let mut contents = String::new();
    file.read_to_string(&mut contents).ok()?;

    Some(strip_trailing_newlines(contents))
}

fn strip_trailing_newlines(mut text: String) -> String {
    let trimmed_len = text.trim_end_matches(['\r', '\n']).len();
    text.truncate(trimmed_len);
    text
}

fn split_command(line: &str) -> Option<(String, Vec<String>)> {
    let mut parts = vec![];
    let mut current = String::new();
    let mut quote: Option<char> = None;
    for c in line.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => current.push(c),
            None => match c {
                '"' | '\'' => quote = Some(c),
                c if c.is_whitespace() => {
                    if !current.is_empty() {
                        parts.push(std::mem::take(&mut current));
                    }
                },
                c => current.push(c),
            }
        }
    }
    if !current.is_empty() {
        parts.push(current);
    }

    let mut parts = parts.into_iter();
    let program = parts.next()?;
    Some((program, parts.collect()))
}

pub fn success_message(message: String) -> bool {
    println!("{message}");
    true
}

pub fn error_message(message: String) -> bool {
    eprintln!("{message}");
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_expand_range_single() {
        let input = vec!["1".to_string()];
        let expected: Vec<String> = vec!["1".to_string()];
        let result: Vec<String> = input.into_iter().expand_range().collect();
        assert_eq!(result, expected);
    }

    #[test]
    fn test_expand_range_range() {
        let input = vec!["1..3".to_string()];
        let expected: Vec<String> = vec!["1".to_string(), "2".to_string(), "3".to_string()];
        let result: Vec<String> = input.into_iter().expand_range().collect();
        assert_eq!(result, expected);
    }

    #[test]
    fn test_expand_range_mixed() {
        let input = vec!["1".to_string(), "3..5".to_string(), "7".to_string()];
        let expected: Vec<String> = vec!["1".to_string(), "3".to_string(), "4".to_string(), "5".to_string(), "7".to_string()];
        let result: Vec<String> = input.into_iter().expand_range().collect();
        assert_eq!(result, expected);
    }

    #[test]
    fn test_expand_range_invalid_range() {
        let input = vec!["1..x".to_string()];
        let result: Vec<String> = input.into_iter().expand_range().collect();
        assert_eq!(result, vec!["1..x".to_string()], "non-numeric range should pass through as a literal id, not panic");
    }

    #[test]
    fn test_parse_ids_single() {
        let input = "1".to_string();
        let expected = vec!["1".to_string()];
        let result = parse_ids(input);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_parse_ids_multiple() {
        let input = "1,2,3".to_string();
        let expected = vec!["1".to_string(), "2".to_string(), "3".to_string()];
        let result = parse_ids(input);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_parse_ids_range() {
        let input = "1..3".to_string();
        let expected = vec!["1".to_string(), "2".to_string(), "3".to_string()];
        let result = parse_ids(input);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_parse_ids_mixed() {
        let input = "1,3..5,7".to_string();
        let expected = vec!["1".to_string(), "3".to_string(), "4".to_string(), "5".to_string(), "7".to_string()];
        let result = parse_ids(input);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_parse_ids_empty() {
        let input = "".to_string();
        let expected: Vec<String> = vec![];
        let result = parse_ids(input);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_parse_ids_trims_whitespace() {
        let result = parse_ids(" 1, 2 ,3 .. 5, ,ABC-7 ".to_string());
        assert_eq!(result, vec!["1", "2", "3", "4", "5", "ABC-7"].into_iter().map(String::from).collect::<Vec<_>>());
    }

    #[test]
    fn test_parse_ids_invalid_range() {
        let input = "1..x".to_string();
        let result = parse_ids(input);
        assert_eq!(result, vec!["1..x".to_string()], "non-numeric range should pass through as a literal id, not panic");
    }

    #[test]
    fn test_capitalize_lowercase() {
        let input = "hello";
        let expected = "Hello".to_string();
        let result = capitalize(input);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_capitalize_unicode() {
        let input = "превед";
        let expected = "Превед".to_string();
        let result = capitalize(input);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_str_to_color_basic() {
        let color_str = "red";
        let expected = Style::new().fg(Red);
        let result = str_to_color(color_str, &None);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_str_to_color_with_style() {
        let color_str = "green";
        let style = Some("bold,underline".to_string());
        let expected = Style::new().fg(Green).bold().underline();
        let result = str_to_color(color_str, &style);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_str_to_color_hex() {
        let color_str = "#00ff00";
        let expected = Style::new().fg(Color::Rgb(0, 255, 0));
        let result = str_to_color(color_str, &None);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_str_to_color_invalid_hex() {
        let color_str = "#zzzzzz";
        let expected = Style::new().fg(Default);
        let result = str_to_color(color_str, &None);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_str_to_color_hex_with_leading_zeros() {
        let result = str_to_color("#000123", &None);
        assert_eq!(result, Style::new().fg(Color::Rgb(0, 1, 35)), "six-digit hex must parse as RGB even when the digits fit in a u8");
        let result = str_to_color("000123", &None);
        assert_eq!(result, Style::new().fg(Color::Rgb(0, 1, 35)), "bare six-digit hex must parse as RGB, not an ANSI fixed color");
    }

    #[test]
    fn test_multi_byte_color_strings_do_not_panic() {
        // Six bytes but not six ASCII hex digits: must be treated as an unknown colour, not sliced.
        for input in ["€€", "#€€", "ééé", "ab€x", "zzzzzz"] {
            assert_eq!(str_to_rgb(input), None, "{input:?} must not parse as RGB");
            assert_eq!(color_str_to_rgb_str(input), "000000", "{input:?} must fall back to black");
            assert_eq!(str_to_color(input, &None), Style::new().fg(Color::Default), "{input:?} must fall back to the default colour");
        }
    }

    #[test]
    fn test_color_str_to_rgb_str_hex_with_leading_zeros() {
        assert_eq!(color_str_to_rgb_str("#000123"), "000123");
        assert_eq!(color_str_to_rgb_str("000200"), "000200");
    }

    #[test]
    fn test_str_to_color_fixed() {
        let color_str = "123";
        let expected = Style::new().fg(Fixed(123));
        let result = str_to_color(color_str, &None);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_str_to_color_default() {
        let color_str = "unknowncolor";
        let expected = Style::new().fg(Default);
        let result = str_to_color(color_str, &None);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_color_str_to_rgb_str_named_colors() {
        let input = "red";
        let expected = "800000".to_string();
        let result = color_str_to_rgb_str(input);
        assert_eq!(result, expected);

        let input = "lightred";
        let expected = "ff0000".to_string();
        let result = color_str_to_rgb_str(input);
        assert_eq!(result, expected);

        let input = "green";
        let expected = "008000".to_string();
        let result = color_str_to_rgb_str(input);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_color_str_to_rgb_str_hex() {
        let input = "#00ff00";
        let expected = "00ff00".to_string();
        let result = color_str_to_rgb_str(input);
        assert_eq!(result, expected);

        let input = "#0000ff";
        let expected = "0000ff".to_string();
        let result = color_str_to_rgb_str(input);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_color_str_to_rgb_str_invalid_hex() {
        let input = "#zzzzzz";
        let expected = "000000".to_string();
        let result = color_str_to_rgb_str(input);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_color_str_to_rgb_str_fixed_color() {
        let input = "123";
        let expected = "87ffff".to_string();
        let result = color_str_to_rgb_str(input);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_color_str_to_rgb_str_default() {
        let input = "unknowncolor";
        let expected = "000000".to_string();
        let result = color_str_to_rgb_str(input);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_expand_range_reversed() {
        let input = vec!["5..3".to_string()];
        let result: Vec<String> = input.into_iter().expand_range().collect();
        assert_eq!(result, vec!["5".to_string(), "4".to_string(), "3".to_string()]);
    }

    #[test]
    fn test_parse_ids_reversed_range() {
        let input = "10..8".to_string();
        let result = parse_ids(input);
        assert_eq!(result, vec!["10".to_string(), "9".to_string(), "8".to_string()]);
    }

    #[test]
    fn test_fixed_color_10_is_bright_green() {
        let result = color_str_to_rgb_str("10");
        assert_eq!(result, "00ff00", "ANSI color 10 should be bright green (00ff00)");
    }

    #[test]
    fn test_fixed_color_11_is_bright_yellow() {
        let result = color_str_to_rgb_str("11");
        assert_eq!(result, "ffff00", "ANSI color 11 should be bright yellow (ffff00)");
    }

    #[test]
    fn test_parse_datetime_to_seconds_invalid_format() {
        let result = std::panic::catch_unwind(|| {
            parse_datetime_to_seconds("not-a-datetime".to_string())
        });
        assert!(result.is_ok(), "parse_datetime_to_seconds should not panic on invalid input");
    }

    #[test]
    fn test_parse_datetime_to_seconds_rfc3339() {
        assert_eq!(parse_datetime_to_seconds("2023-11-14T22:13:20Z".to_string()), "1700000000");
        assert_eq!(parse_datetime_to_seconds("2023-11-14T22:13:20.123Z".to_string()), "1700000000");
        assert_eq!(parse_datetime_to_seconds("2023-11-15T00:13:20.000+02:00".to_string()), "1700000000");
    }

    #[test]
    fn test_format_datetime() {
        assert_eq!(format_datetime(0), "");
        assert_eq!(format_datetime(1700000000).len(), "2023-11-14 22:13".len());
        assert!(format_datetime(1700000000).starts_with("2023-11-1"));
    }

    #[test]
    fn test_format_datetime_out_of_range_does_not_panic() {
        assert_eq!(format_datetime(99999999999999999), "");
        assert_eq!(format_datetime(u64::MAX), "");
    }

    #[test]
    fn test_parse_date_valid() {
        assert_eq!(parse_date(Some("2024-03-12".to_string())), Some(jiff::civil::date(2024, 3, 12)));
        assert_eq!(parse_date(Some("2024-02-30".to_string())), None);
        assert_eq!(parse_date(None), None);
    }

    #[test]
    fn test_parse_bool_true_values() {
        assert_eq!(parse_bool("true"), Ok(true));
        assert_eq!(parse_bool("y"), Ok(true));
        assert_eq!(parse_bool("Y"), Ok(true));
        assert_eq!(parse_bool("1"), Ok(true));
    }

    #[test]
    fn test_parse_bool_false_values() {
        assert_eq!(parse_bool("false"), Ok(false));
        assert_eq!(parse_bool("n"), Ok(false));
        assert_eq!(parse_bool("N"), Ok(false));
        assert_eq!(parse_bool("0"), Ok(false));
    }

    #[test]
    fn test_parse_bool_invalid() {
        assert!(parse_bool("not_a_bool").is_err());
    }

    // On Windows the notepad fallback would actually launch and block on user input.
    #[cfg(not(windows))]
    #[test]
    fn test_get_text_from_editor_both_fail() {
        let prev_editor = std::env::var("EDITOR").ok();
        let prev_visual = std::env::var("VISUAL").ok();
        let prev_git_editor = std::env::var("GIT_EDITOR").ok();
        unsafe {
            std::env::set_var("GIT_EDITOR", "/nonexistent/editor/path");
            std::env::remove_var("VISUAL");
            std::env::remove_var("EDITOR");
        }
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            get_text_from_editor(None)
        }));
        unsafe {
            if let Some(v) = prev_editor { std::env::set_var("EDITOR", v); }
            if let Some(v) = prev_visual { std::env::set_var("VISUAL", v); }
            if let Some(v) = prev_git_editor { std::env::set_var("GIT_EDITOR", v); }
        }
        assert!(result.is_ok(), "get_text_from_editor should not panic when both editor and notepad fail");
    }

    #[test]
    fn test_strip_trailing_newlines() {
        assert_eq!(strip_trailing_newlines("CLOSED\n".to_string()), "CLOSED");
        assert_eq!(strip_trailing_newlines("CLOSED\r\n".to_string()), "CLOSED");
        assert_eq!(strip_trailing_newlines("line one\nline two\n\n".to_string()), "line one\nline two");
        assert_eq!(strip_trailing_newlines("no newline".to_string()), "no newline");
        assert_eq!(strip_trailing_newlines("\n".to_string()), "");
        assert_eq!(strip_trailing_newlines("".to_string()), "");
    }

    #[test]
    fn test_split_command_with_args() {
        assert_eq!(split_command("code --wait"), Some(("code".to_string(), vec!["--wait".to_string()])));
        assert_eq!(split_command("vim"), Some(("vim".to_string(), vec![])));
        assert_eq!(split_command("subl -w -n"), Some(("subl".to_string(), vec!["-w".to_string(), "-n".to_string()])));
    }

    #[test]
    fn test_split_command_quoted_program() {
        assert_eq!(
            split_command("\"C:\\Program Files\\Editor\\ed.exe\" -w"),
            Some(("C:\\Program Files\\Editor\\ed.exe".to_string(), vec!["-w".to_string()]))
        );
        assert_eq!(
            split_command("'/usr/local/bin/my editor' --flag"),
            Some(("/usr/local/bin/my editor".to_string(), vec!["--flag".to_string()]))
        );
    }

    #[test]
    fn test_split_command_empty() {
        assert_eq!(split_command(""), None);
        assert_eq!(split_command("   "), None);
    }

    #[test]
    fn test_parse_date_invalid_format() {
        let result = std::panic::catch_unwind(|| {
            parse_date(Some("not-a-date".to_string()))
        });
        assert!(result.is_ok(), "parse_date should not panic on invalid input");
        assert!(result.unwrap().is_none(), "parse_date should return None for invalid date");
    }
}