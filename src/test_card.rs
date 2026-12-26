use std::fmt::Write;

use crate::clock::Clock;
use crate::screen::{self, HEIGHT, WIDTH};

const FILENAME_PREFIX: &str = "screen-test1-";

const PANGRAM: &str = "the quick brown fox jumps over the lazy dog 0123456789";

const TINY_PARAGRAPH: [&str; 11] = [
    "Tiny5 at 8 px, 9 px apart",
    "This is a pixel font, drawn on",
    "the same grid as the screen,",
    "so each stroke is exactly one",
    "pixel wide and stays sharp.",
    "09:00 Stand-up",
    "10:30 Dentist, High Street",
    "13:00 Lunch with Sam",
    "15:45 School run",
    "18:20 Train, platform 4",
    "Mon 7° Tue 9° Wed 4° Thu 6°",
];

const INTER_PARAGRAPH: [&str; 7] = [
    "Inter at 11 px, 14 apart",
    "An ordinary font, with",
    "edges rounded to the",
    "nearest whole pixel.",
    "09:00 Stand-up",
    "10:30 Dentist",
    "13:00 Lunch with Sam",
];

/// How often each pixel in a four by four block turns black as a grey gets darker.
const DITHER: [[u32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

pub fn filename() -> String {
    format!("{FILENAME_PREFIX}{}", Clock::now().timestamp())
}

pub fn is_filename(filename: &str) -> bool {
    filename.starts_with(FILENAME_PREFIX)
}

/// Draw text, lines and shades at a range of sizes, to show how much detail a panel can hold.
pub fn render() -> laravel::Result<Vec<u8>> {
    let mut card = String::new();

    // The outermost pixels, to show whether the bezel hides any...
    card += &pixels(0, 0, WIDTH, HEIGHT, |x, y| {
        x == 0 || y == 0 || x == WIDTH - 1 || y == HEIGHT - 1
    });

    card += &text(16, 26, "Inter", 16, "Ferropaper test card");
    card += &format!(
        r#"<g text-anchor="end">{}</g>"#,
        text(784, 26, "Inter", 12, "800 × 480, black and white")
    );

    let mut baseline = 38;
    for (font, sizes) in [
        ("Inter", &[8, 9, 10, 11, 12, 14, 16, 20, 24, 32, 48][..]),
        ("Tiny5", &[8, 16, 24]),
        ("Instrument Serif", &[16, 24, 32]),
    ] {
        for &size in sizes {
            baseline += size + 4;
            let sample = format!("{font}, {PANGRAM} ");
            let longest = sample.len().min(900 / size as usize);
            let last_space = sample[..longest].rfind(' ').expect("every size fits a word");

            card += &text(16, baseline, "Inter", 12, &size.to_string());
            card += &text(36, baseline, font, size, &sample[..last_space]);
        }
        baseline += 10;
    }

    card += &text(504, 54, "Inter", 12, "Lines: 1, 2, 3 and 4 px");
    for (y, weight) in [(62, 1), (69, 2), (77, 3), (86, 4)] {
        card += &pixels(504, y, 280, weight, |_, _| true);
    }

    card += &text(504, 112, "Inter", 12, "Stripes: 1, 2 and 3 px");
    card += &text(504, 180, "Inter", 12, "Checks: 1, 2, 3, 4, 6 and 8 px");
    for (column, size) in [1, 2, 3].into_iter().enumerate() {
        let x = 504 + column as u32 * 48;
        card += &pixels(x, 120, 40, 40, |x, _| x / size % 2 == 0);
        card += &pixels(x + 144, 120, 40, 40, |_, y| y / size % 2 == 0);
    }
    for (column, size) in [1, 2, 3, 4, 6, 8].into_iter().enumerate() {
        card += &pixels(504 + column as u32 * 48, 188, 40, 40, |x, y| {
            (x / size + y / size) % 2 == 0
        });
    }

    card += &text(504, 248, "Inter", 12, "Dithered greys: 1/8 to 8/8 black");
    for shade in 1..=8 {
        card += &pixels(504 + (shade - 1) * 35, 256, 35, 40, |x, y| {
            DITHER[y as usize % 4][x as usize % 4] < shade * 2
        });
    }

    card += &text(504, 316, "Inter", 12, "Squares: 1, 2, 3, 4, 6, 8, 12 and 16 px");
    for (column, size) in [1, 2, 3, 4, 6, 8, 12, 16].into_iter().enumerate() {
        card += &pixels(504 + column as u32 * 35, 324, size, size, |_, _| true);
    }

    for (line, words) in (0..).zip(TINY_PARAGRAPH) {
        card += &text(504, 368 + line * 9, "Tiny5", 8, words);
    }
    for (line, words) in (0..).zip(INTER_PARAGRAPH) {
        card += &text(648, 370 + line * 14, "Inter", 11, words);
    }

    screen::render(&card)
}

fn text(x: u32, baseline: u32, font: &str, size: u32, words: &str) -> String {
    let weight = if font == "Inter" { 500 } else { 400 };

    format!(
        r#"<text x="{x}" y="{baseline}" font-family="{font}" font-weight="{weight}" font-size="{size}">{words}</text>"#
    )
}

/// Fill the pixels of a rectangle that `is_black` picks, given their position within it.
fn pixels(left: u32, top: u32, width: u32, height: u32, is_black: impl Fn(u32, u32) -> bool) -> String {
    let mut path = String::from(r#"<path shape-rendering="crispEdges" d=""#);

    for y in 0..height {
        for x in (0..width).filter(|&x| is_black(x, y)) {
            write!(path, "M{} {}h1v1h-1z", left + x, top + y).expect("writing to a string never fails");
        }
    }

    path + r#""/>"#
}
