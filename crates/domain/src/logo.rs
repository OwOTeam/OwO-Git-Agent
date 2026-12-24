//! Finds files that look like the logo of a project.

use std::collections::BTreeMap;

/// More are not worth choosing from.
const MOST: usize = 24;

const IMAGES: [&str; 6] = ["svg", "png", "webp", "ico", "jpg", "jpeg"];

/// Folders with images that belong to something else.
const FOREIGN: [&str; 14] = [
    "node_modules",
    "vendor",
    "third_party",
    "thirdparty",
    "external",
    "target",
    "dist",
    "build",
    "test",
    "tests",
    "testdata",
    "fixtures",
    "examples",
    "samples",
];

/// Words that describe a version of the same design: size, colour or place.
const VARIANTS: [&str; 24] = [
    "dark",
    "light",
    "white",
    "black",
    "mono",
    "small",
    "large",
    "big",
    "mini",
    "round",
    "square",
    "foreground",
    "background",
    "monochrome",
    "maskable",
    "apple",
    "touch",
    "android",
    "chrome",
    "mstile",
    "transparent",
    "retina",
    "x",
    "px",
];

/// Best candidate first. Sizes and colours of one design count as one, so a
/// project with a single design needs no question.
pub fn find_logos<'a>(paths: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut designs: BTreeMap<String, (i32, &str)> = BTreeMap::new();
    for path in paths {
        let Some((design, score)) = rate(path) else {
            continue;
        };
        let best = designs.entry(design).or_insert((i32::MIN, path));
        if score > best.0 {
            *best = (score, path);
        }
    }
    let mut found: Vec<(i32, &str)> = designs.into_values().collect();
    found.sort_by_key(|(score, path)| (-score, path.len(), *path));
    found
        .into_iter()
        .take(MOST)
        .map(|(_, path)| path.to_owned())
        .collect()
}

pub fn is_image(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, ending)| IMAGES.contains(&ending.to_lowercase().as_str()))
}

/// The name of the design and how likely it is the logo.
fn rate(path: &str) -> Option<(String, i32)> {
    let (folder, file) = path.rsplit_once('/').unwrap_or(("", path));
    let (stem, ending) = file.rsplit_once('.')?;
    let format = IMAGES
        .iter()
        .position(|known| ending.eq_ignore_ascii_case(known))?;
    let folders: Vec<String> = folder.split('/').map(str::to_lowercase).collect();
    if folders.iter().any(|name| FOREIGN.contains(&name.as_str())) {
        return None;
    }
    let words = words(stem);
    let has = |word: &str| words.iter().any(|known| known == word);
    let kind = if has("logo") || has("logotype") {
        300
    } else if has("appicon") || has("launcher") || (has("app") && has("icon")) {
        250
    } else if has("favicon") {
        150
    } else if words.first().is_some_and(|word| word == "icon")
        || (has("icon") && has("apple") && has("touch"))
    {
        200
    } else {
        return None;
    };
    let main: Vec<&str> = words
        .iter()
        .map(String::as_str)
        .filter(|word| !is_variant(word))
        .collect();
    let variants = (words.len() - main.len()) as i32;
    let depth = folders.iter().filter(|name| !name.is_empty()).count() as i32;
    let score = kind - 8 * format as i32 - 6 * variants - 3 * depth;
    // `icon-512.png` and `apple-touch-icon.png` are both the icon.
    Some((main.join("-"), score))
}

fn is_variant(word: &str) -> bool {
    VARIANTS.contains(&word) || word.starts_with(|first: char| first.is_ascii_digit())
}

/// Splits `AppIcon-512@2x` into `app`, `icon`, `512`, `2x`.
fn words(stem: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut before = ' ';
    for letter in stem.chars() {
        let starts = letter.is_uppercase() && before.is_lowercase();
        if starts || !letter.is_alphanumeric() {
            words.push(String::new());
        }
        if letter.is_alphanumeric()
            && let Some(word) = words.last_mut()
        {
            word.extend(letter.to_lowercase());
        }
        before = letter;
    }
    words.retain(|word| !word.is_empty());
    words
}

/// Endings that say little about what a project is written in.
const NEUTRAL: [&str; 22] = [
    "md",
    "txt",
    "json",
    "jsonc",
    "lock",
    "yml",
    "yaml",
    "toml",
    "xml",
    "ini",
    "cfg",
    "conf",
    "log",
    "csv",
    "map",
    "sum",
    "mod",
    "pdf",
    "gitignore",
    "license",
    "example",
    "snap",
];

/// The most frequent file ending, for the icon of a project without a logo.
pub fn main_ending<'a>(paths: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let mut counts: BTreeMap<String, u32> = BTreeMap::new();
    for path in paths {
        let foreign = path
            .split('/')
            .any(|part| FOREIGN[..7].contains(&part.to_lowercase().as_str()));
        let file = path.rsplit('/').next().unwrap_or(path);
        let Some((stem, ending)) = file.rsplit_once('.') else {
            continue;
        };
        let ending = ending.to_lowercase();
        let media = is_image(file) || ["woff", "woff2", "ttf", "mp4"].contains(&ending.as_str());
        if foreign || media || stem.is_empty() || NEUTRAL.contains(&ending.as_str()) {
            continue;
        }
        *counts.entry(ending).or_default() += 1;
    }
    // The first of equals, so that the answer does not change between calls.
    let most = counts.values().max().copied()?;
    counts
        .into_iter()
        .find(|(_, count)| *count == most)
        .map(|(ending, _)| ending)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_of_one_design_are_one_candidate() {
        let found = find_logos([
            "web/public/logo-dark.svg",
            "web/public/logo.svg",
            "web/public/logo-512.png",
            "docs/logo@2x.png",
        ]);
        assert_eq!(found, ["web/public/logo.svg"]);
    }

    #[test]
    fn different_designs_are_offered_best_first() {
        let found = find_logos([
            "frontend/public/favicon.ico",
            "frontend/public/favicon.svg",
            "frontend/public/apple-touch-icon.png",
            "frontend/public/brand/recorder-logo.svg",
            "frontend/public/brand/recorder-logo.png",
        ]);
        assert_eq!(
            found,
            [
                "frontend/public/brand/recorder-logo.svg",
                "frontend/public/apple-touch-icon.png",
                "frontend/public/favicon.svg",
            ]
        );
    }

    #[test]
    fn other_images_are_left_out() {
        let none = find_logos([
            "node_modules/x/logo.svg",
            "tests/logo.png",
            "src/logo.ts",
            "src/icons/arrow-icon.svg",
            "docs/silicon.png",
            "logo",
        ]);
        assert!(none.is_empty(), "{none:?}");
    }

    #[test]
    fn names_the_main_language() {
        let files = [
            "a.rs",
            "b.rs",
            "c.ts",
            "README.md",
            "x.json",
            "y.json",
            "z.json",
        ];
        assert_eq!(main_ending(files).as_deref(), Some("rs"));
        assert_eq!(main_ending(["README.md", ".gitignore", "a.png"]), None);
    }
}
