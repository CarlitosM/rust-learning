use crate::commands::{Command, CommandType};
use crate::error::ProcessError;

use std::collections::{HashMap, HashSet};
use std::fs::read_to_string;
use std::io::{self, BufRead};

pub fn process_text(file_name: Option<&str>, command: &Command) -> Result<String, ProcessError> {
    let text: Vec<String> = if let Some(file_name) = &file_name {
        read_to_string(file_name)?
            .lines()
            .map(|s| s.trim().to_owned())
            .collect()
    } else {
        println!("Enter text (Ctrl+D to end):");
        io::stdin().lock().lines().collect::<Result<Vec<_>, _>>()?
    };

    if text.is_empty() {
        return Err(ProcessError::NoText);
    }

    let result = match &command.cmd {
        CommandType::Stats => {
            let stats_results = Stats::new(&text).print_results();
            if let Some(file_name) = &file_name {
                format!("File: {file_name}\n{stats_results}")
            } else {
                stats_results
            }
        }
        CommandType::Find(search) => {
            Find::new(&text, search, command.case_sensitive).print_results()
        }
        CommandType::Top(qty) => TopWords::new(&text, *qty).print_results(),
        CommandType::Filter(pattern) => {
            Filtered::new(&text, pattern, command.case_sensitive).print_results()
        }
        CommandType::Longest => LongestLine::new(&text).print_results(),
        CommandType::Replace(pattern, replacement) => {
            ReplaceWith::new(&text, pattern, replacement, command.case_sensitive).print_results()
        }
        CommandType::Unique => UniqueLines::new(&text).print_results(),
    };

    Ok(result)
}

trait Results {
    fn print_results(&self) -> String;
}

#[derive(Debug)]
struct Stats {
    line_count: usize,
    word_count: usize,
    /// Total character count across all lines, excluding line-ending characters.
    char_count: usize,
    unique_words: usize,
}

impl Stats {
    fn new(text: &[String]) -> Self {
        let mut word_count = 0;
        let mut char_count = 0;
        let mut distinct_words = HashSet::new();

        for line in text {
            char_count += line.chars().count();

            line.split_whitespace().for_each(|word| {
                word_count += 1;
                distinct_words.insert(word);
            });
        }

        Self {
            line_count: text.len(),
            word_count,
            char_count,
            unique_words: distinct_words.len(),
        }
    }
}

impl Results for Stats {
    fn print_results(&self) -> String {
        format!(
            "Lines: {}\nWords: {}\nCharacters: {}\nUnique words: {}",
            self.line_count, self.word_count, self.char_count, self.unique_words
        )
    }
}

#[derive(Debug)]
struct FoundLine {
    line: String,
    line_number: usize,
}

#[derive(Debug)]
struct Find {
    lines: Vec<FoundLine>,
}

impl Find {
    fn new(text: &[String], search: &str, case_sensitive: bool) -> Self {
        let lines = text
            .iter()
            .enumerate()
            .filter(|(_, line)| {
                if case_sensitive {
                    line.contains(search)
                } else {
                    line.to_lowercase().contains(&search.to_lowercase())
                }
            })
            .map(|(line_number, line)| FoundLine {
                line: line.clone(),
                line_number: line_number + 1,
            })
            .collect();

        Self { lines }
    }
}

impl Results for Find {
    fn print_results(&self) -> String {
        self.lines
            .iter()
            .map(|line| format!("Line {}: {}", line.line_number, line.line))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[derive(Debug)]
struct TopWord {
    word: String,
    count: usize,
}

#[derive(Debug)]
struct TopWords {
    words: Vec<TopWord>,
}

impl TopWords {
    fn new(text: &[String], qty: usize) -> Self {
        let mut words = HashMap::new();

        for line in text {
            for word in line.split_whitespace() {
                let key = word
                    .trim_matches(|c: char| c.is_ascii_punctuation())
                    .to_lowercase();

                *words.entry(key).or_default() += 1;
            }
        }

        let mut words: Vec<_> = words
            .into_iter()
            .map(|(word, count)| TopWord { word, count })
            .collect();

        words.sort_by_key(|b| std::cmp::Reverse(b.count));
        words.truncate(qty);

        Self { words }
    }
}

impl Results for TopWords {
    fn print_results(&self) -> String {
        self.words
            .iter()
            .enumerate()
            .map(|(idx, top_word)| format!("{}. {}: ({})", idx + 1, top_word.word, top_word.count))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

struct Filtered {
    lines: Vec<String>,
}

impl Filtered {
    fn new(text: &[String], pattern: &str, case_sensitive: bool) -> Self {
        let lines = text
            .iter()
            .filter(|line| {
                if case_sensitive {
                    line.contains(pattern)
                } else {
                    line.to_lowercase().contains(&pattern.to_lowercase())
                }
            })
            .cloned()
            .collect();

        Self { lines }
    }
}

impl Results for Filtered {
    fn print_results(&self) -> String {
        if self.lines.is_empty() {
            return "No lines matched the provided pattern".to_string();
        }

        self.lines.join("\n")
    }
}

#[derive(Debug)]
struct LongestLine {
    line: String,
    length: usize,
    line_number: usize,
}

impl LongestLine {
    fn new(text: &[String]) -> Self {
        text.iter()
            .enumerate()
            .max_by_key(|(_, line)| line.chars().count())
            .map_or_else(
                // note: shouldn't ever hit the default case as it is guarded against earlier in the program
                || Self {
                    line: String::new(),
                    length: 0,
                    line_number: 0,
                },
                |(line_number, line)| Self {
                    line: line.clone(),
                    length: line.chars().count(),
                    line_number: line_number + 1,
                },
            )
    }
}

impl Results for LongestLine {
    fn print_results(&self) -> String {
        format!(
            "Longest line (line {}, {} chars):\n{}",
            self.line_number, self.length, self.line
        )
    }
}

struct ReplaceWith {
    replaced: Vec<String>,
}

impl ReplaceWith {
    fn new(text: &[String], pattern: &str, replacement: &str, case_sensitive: bool) -> Self {
        let replaced = text
            .iter()
            .map(|line| {
                if case_sensitive {
                    line.replace(pattern, replacement)
                } else {
                    ReplaceWith::case_insensitive_replace(line.as_str(), pattern, replacement)
                }
            })
            .collect::<Vec<_>>();

        Self { replaced }
    }

    fn case_insensitive_replace(line: &str, pattern: &str, replacement: &str) -> String {
        let lower_line = line.to_lowercase();
        let lower_pattern = pattern.to_lowercase();
        let pattern_len = pattern.len();

        let mut result = String::new();
        let mut rest = line;
        let mut lower_rest = lower_line.as_str();

        while let Some(idx) = lower_rest.find(lower_pattern.as_str()) {
            result.push_str(&rest[..idx]);
            result.push_str(replacement);
            rest = &rest[idx + pattern_len..];
            lower_rest = &lower_rest[idx + pattern_len..];
        }

        result.push_str(rest);
        result
    }
}

impl Results for ReplaceWith {
    fn print_results(&self) -> String {
        self.replaced.join("\n")
    }
}

struct UniqueLines {
    lines: Vec<String>,
}

impl UniqueLines {
    fn new(text: &[String]) -> Self {
        let mut line_counts: HashMap<&str, usize> = HashMap::new();

        for line in text {
            *line_counts.entry(line.as_str()).or_default() += 1;
        }

        let lines = text
            .iter()
            .filter(|line| line_counts[line.as_str()] == 1)
            .cloned()
            .collect();

        Self { lines }
    }
}

impl Results for UniqueLines {
    fn print_results(&self) -> String {
        self.lines.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|line| line.to_string()).collect()
    }

    #[test]
    fn new_counts_lines_words_characters_and_unique_words() {
        let input = text(&["Rust is fast", "Rust is memory-safe"]);

        let stats = Stats::new(&input);

        assert_eq!(stats.line_count, 2);
        assert_eq!(stats.word_count, 6);
        assert_eq!(stats.char_count, 31);
        assert_eq!(stats.unique_words, 4);
    }

    #[test]
    fn new_counts_blank_and_whitespace_only_lines_without_words() {
        let input = text(&["", "   ", "\t"]);

        let stats = Stats::new(&input);

        assert_eq!(stats.line_count, 3);
        assert_eq!(stats.word_count, 0);
        assert_eq!(stats.char_count, 4);
        assert_eq!(stats.unique_words, 0);
    }

    #[test]
    fn print_results_formats_stats_summary() {
        let stats = Stats {
            line_count: 2,
            word_count: 4,
            char_count: 19,
            unique_words: 4,
        };

        assert_eq!(
            stats.print_results(),
            "Lines: 2\nWords: 4\nCharacters: 19\nUnique words: 4"
        );
    }

    #[test]
    fn find_new_collects_matching_lines_with_one_based_line_numbers() {
        let input = text(&[
            "Rust is fast",
            "Python is readable",
            "Learning Rust takes practice",
        ]);

        let find = Find::new(&input, "Rust", true);

        assert_eq!(find.lines.len(), 2);
        assert_eq!(find.lines[0].line, "Rust is fast");
        assert_eq!(find.lines[0].line_number, 1);
        assert_eq!(find.lines[1].line, "Learning Rust takes practice");
        assert_eq!(find.lines[1].line_number, 3);
    }

    #[test]
    fn find_new_excludes_non_matching_lines() {
        let input = text(&["alpha", "beta", "gamma"]);

        let find = Find::new(&input, "ta", true);

        assert_eq!(find.lines.len(), 1);
        assert_eq!(find.lines[0].line, "beta");
        assert_eq!(find.lines[0].line_number, 2);
    }

    #[test]
    fn find_new_returns_empty_results_when_pattern_is_not_found() {
        let input = text(&["alpha", "beta", "gamma"]);

        let find = Find::new(&input, "delta", true);

        assert!(find.lines.is_empty());
    }

    #[test]
    fn find_new_matches_case_sensitively() {
        let input = text(&["Rust", "rust", "RUST"]);

        let find = Find::new(&input, "Rust", true);

        assert_eq!(find.lines.len(), 1);
        assert_eq!(find.lines[0].line, "Rust");
        assert_eq!(find.lines[0].line_number, 1);
    }

    #[test]
    fn find_new_matches_case_insensitively_when_case_sensitive_is_false() {
        let input = text(&["Rust", "rust", "RUST"]);

        let find = Find::new(&input, "rust", false);

        assert_eq!(find.lines.len(), 3);
        assert_eq!(find.lines[0].line, "Rust");
        assert_eq!(find.lines[0].line_number, 1);
        assert_eq!(find.lines[1].line, "rust");
        assert_eq!(find.lines[1].line_number, 2);
        assert_eq!(find.lines[2].line, "RUST");
        assert_eq!(find.lines[2].line_number, 3);
    }

    #[test]
    fn find_print_results_formats_matching_lines() {
        let find = Find {
            lines: vec![
                FoundLine {
                    line: "Rust is fast".to_string(),
                    line_number: 1,
                },
                FoundLine {
                    line: "Learning Rust takes practice".to_string(),
                    line_number: 3,
                },
            ],
        };

        assert_eq!(
            find.print_results(),
            "Line 1: Rust is fast\nLine 3: Learning Rust takes practice"
        );
    }

    #[test]
    fn find_print_results_formats_single_match_without_trailing_newline() {
        let find = Find {
            lines: vec![FoundLine {
                line: "only match".to_string(),
                line_number: 2,
            }],
        };

        assert_eq!(find.print_results(), "Line 2: only match");
    }

    #[test]
    fn find_print_results_returns_empty_string_for_no_matches() {
        let find = Find { lines: Vec::new() };

        assert_eq!(find.print_results(), "");
    }

    #[test]
    fn top_words_new_counts_words_case_insensitively_and_ignores_punctuation() {
        let input = text(&[
            "Rust, rust! RUST. rust:",
            "safe? safe; safe",
            "fast; fast",
            "reliable",
        ]);

        let top_words = TopWords::new(&input, 4);

        assert_eq!(top_words.words.len(), 4);
        assert_eq!(top_words.words[0].word, "rust");
        assert_eq!(top_words.words[0].count, 4);
        assert_eq!(top_words.words[1].word, "safe");
        assert_eq!(top_words.words[1].count, 3);
        assert_eq!(top_words.words[2].word, "fast");
        assert_eq!(top_words.words[2].count, 2);
        assert_eq!(top_words.words[3].word, "reliable");
        assert_eq!(top_words.words[3].count, 1);
    }

    #[test]
    fn top_words_new_sorts_by_count_and_truncates_to_requested_quantity() {
        let input = text(&[
            "rust rust rust rust",
            "memory memory memory",
            "safe safe",
            "fast",
        ]);

        let top_words = TopWords::new(&input, 3);

        assert_eq!(top_words.words.len(), 3);
        assert_eq!(top_words.words[0].word, "rust");
        assert_eq!(top_words.words[0].count, 4);
        assert_eq!(top_words.words[1].word, "memory");
        assert_eq!(top_words.words[1].count, 3);
        assert_eq!(top_words.words[2].word, "safe");
        assert_eq!(top_words.words[2].count, 2);
    }

    #[test]
    fn top_words_print_results_formats_ranked_words() {
        let top_words = TopWords {
            words: vec![
                TopWord {
                    word: "rust".to_string(),
                    count: 4,
                },
                TopWord {
                    word: "memory".to_string(),
                    count: 3,
                },
                TopWord {
                    word: "safe".to_string(),
                    count: 2,
                },
            ],
        };

        assert_eq!(
            top_words.print_results(),
            "1. rust: (4)\n2. memory: (3)\n3. safe: (2)"
        );
    }

    #[test]
    fn top_words_print_results_formats_single_word_without_trailing_newline() {
        let top_words = TopWords {
            words: vec![TopWord {
                word: "rust".to_string(),
                count: 1,
            }],
        };

        assert_eq!(top_words.print_results(), "1. rust: (1)");
    }

    #[test]
    fn top_words_print_results_returns_empty_string_for_no_words() {
        let top_words = TopWords { words: Vec::new() };

        assert_eq!(top_words.print_results(), "");
    }

    #[test]
    fn filtered_new_collects_matching_lines_in_original_order() {
        let input = text(&[
            "Rust is fast",
            "Python is readable",
            "Learning Rust takes practice",
        ]);

        let filtered = Filtered::new(&input, "Rust", true);

        assert_eq!(filtered.lines.len(), 2);
        assert_eq!(filtered.lines[0], "Rust is fast");
        assert_eq!(filtered.lines[1], "Learning Rust takes practice");
    }

    #[test]
    fn filtered_new_excludes_non_matching_lines() {
        let input = text(&["alpha", "beta", "gamma"]);

        let filtered = Filtered::new(&input, "ta", true);

        assert_eq!(filtered.lines.len(), 1);
        assert_eq!(filtered.lines[0], "beta");
    }

    #[test]
    fn filtered_new_returns_empty_results_when_pattern_is_not_found() {
        let input = text(&["alpha", "beta", "gamma"]);

        let filtered = Filtered::new(&input, "delta", true);

        assert!(filtered.lines.is_empty());
    }

    #[test]
    fn filtered_new_matches_case_sensitively() {
        let input = text(&["Rust", "rust", "RUST"]);

        let filtered = Filtered::new(&input, "Rust", true);

        assert_eq!(filtered.lines.len(), 1);
        assert_eq!(filtered.lines[0], "Rust");
    }

    #[test]
    fn filtered_new_matches_case_insensitively_when_case_sensitive_is_false() {
        let input = text(&["Rust", "rust", "RUST"]);

        let filtered = Filtered::new(&input, "rust", false);

        assert_eq!(filtered.lines.len(), 3);
        assert_eq!(filtered.lines[0], "Rust");
        assert_eq!(filtered.lines[1], "rust");
        assert_eq!(filtered.lines[2], "RUST");
    }

    #[test]
    fn filtered_print_results_formats_matching_lines() {
        let filtered = Filtered {
            lines: vec![
                "Rust is fast".to_string(),
                "Learning Rust takes practice".to_string(),
            ],
        };

        assert_eq!(
            filtered.print_results(),
            "Rust is fast\nLearning Rust takes practice"
        );
    }

    #[test]
    fn filtered_print_results_formats_single_match_without_trailing_newline() {
        let filtered = Filtered {
            lines: vec!["only match".to_string()],
        };

        assert_eq!(filtered.print_results(), "only match");
    }

    #[test]
    fn filtered_print_results_returns_no_matches_message_for_no_matches() {
        let filtered = Filtered { lines: Vec::new() };

        assert_eq!(
            filtered.print_results(),
            "No lines matched the provided pattern"
        );
    }

    #[test]
    fn longest_line_new_selects_longest_line_with_one_based_line_number() {
        let input = text(&["short", "éééé", "abcdef"]);

        let longest_line = LongestLine::new(&input);

        assert_eq!(longest_line.line, "abcdef");
        assert_eq!(longest_line.length, 6);
        assert_eq!(longest_line.line_number, 3);
    }

    #[test]
    fn longest_line_new_returns_default_for_empty_input() {
        let input = Vec::new();

        let longest_line = LongestLine::new(&input);

        assert_eq!(longest_line.line, "");
        assert_eq!(longest_line.length, 0);
        assert_eq!(longest_line.line_number, 0);
    }

    #[test]
    fn longest_line_print_results_formats_longest_line_summary() {
        let longest_line = LongestLine {
            line: "the longest line in this input".to_string(),
            length: 30,
            line_number: 3,
        };

        assert_eq!(
            longest_line.print_results(),
            "Longest line (line 3, 30 chars):\nthe longest line in this input"
        );
    }

    #[test]
    fn replace_with_new_replaces_all_case_sensitive_matches() {
        let input = text(&["Rust is Rust", "rust is different"]);

        let replace_with = ReplaceWith::new(&input, "Rust", "Go", true);

        assert_eq!(replace_with.replaced.len(), 2);
        assert_eq!(replace_with.replaced[0], "Go is Go");
        assert_eq!(replace_with.replaced[1], "rust is different");
    }

    #[test]
    fn replace_with_new_leaves_non_matching_lines_unchanged_when_case_sensitive() {
        let input = text(&["alpha", "beta", "gamma"]);

        let replace_with = ReplaceWith::new(&input, "delta", "omega", true);

        assert_eq!(replace_with.replaced.len(), 3);
        assert_eq!(replace_with.replaced[0], "alpha");
        assert_eq!(replace_with.replaced[1], "beta");
        assert_eq!(replace_with.replaced[2], "gamma");
    }

    #[test]
    fn replace_with_new_replaces_all_case_insensitive_matches() {
        let input = text(&["Rust rust RUST", "Trust Rust"]);

        let replace_with = ReplaceWith::new(&input, "rust", "Go", false);

        assert_eq!(replace_with.replaced.len(), 2);
        assert_eq!(replace_with.replaced[0], "Go Go Go");
        assert_eq!(replace_with.replaced[1], "TGo Go");
    }

    #[test]
    fn replace_with_new_leaves_non_matching_lines_unchanged_when_case_insensitive() {
        let input = text(&["alpha", "beta", "gamma"]);

        let replace_with = ReplaceWith::new(&input, "delta", "omega", false);

        assert_eq!(replace_with.replaced.len(), 3);
        assert_eq!(replace_with.replaced[0], "alpha");
        assert_eq!(replace_with.replaced[1], "beta");
        assert_eq!(replace_with.replaced[2], "gamma");
    }

    #[test]
    fn replace_with_print_results_formats_replaced_lines() {
        let replace_with = ReplaceWith {
            replaced: vec![
                "Go is fast".to_string(),
                "Learning Go takes practice".to_string(),
            ],
        };

        assert_eq!(
            replace_with.print_results(),
            "Go is fast\nLearning Go takes practice"
        );
    }

    #[test]
    fn replace_with_print_results_formats_single_line_without_trailing_newline() {
        let replace_with = ReplaceWith {
            replaced: vec!["only line".to_string()],
        };

        assert_eq!(replace_with.print_results(), "only line");
    }

    #[test]
    fn replace_with_print_results_returns_empty_string_for_no_lines() {
        let replace_with = ReplaceWith {
            replaced: Vec::new(),
        };

        assert_eq!(replace_with.print_results(), "");
    }

    #[test]
    fn unique_lines_new_collects_only_lines_that_appear_once() {
        let input = text(&["alpha", "beta", "alpha", "gamma", "beta", "delta"]);

        let unique_lines = UniqueLines::new(&input);

        assert_eq!(unique_lines.lines.len(), 2);
        assert_eq!(unique_lines.lines[0], "gamma");
        assert_eq!(unique_lines.lines[1], "delta");
    }

    #[test]
    fn unique_lines_new_preserves_original_order() {
        let input = text(&["third", "repeat", "first", "second", "repeat"]);

        let unique_lines = UniqueLines::new(&input);

        assert_eq!(unique_lines.lines, vec!["third", "first", "second"]);
    }

    #[test]
    fn unique_lines_new_returns_empty_when_every_line_repeats() {
        let input = text(&["alpha", "beta", "alpha", "beta"]);

        let unique_lines = UniqueLines::new(&input);

        assert!(unique_lines.lines.is_empty());
    }

    #[test]
    fn unique_lines_print_results_formats_lines_without_trailing_newline() {
        let unique_lines = UniqueLines {
            lines: vec![
                "first unique line".to_string(),
                "second unique line".to_string(),
            ],
        };

        assert_eq!(
            unique_lines.print_results(),
            "first unique line\nsecond unique line"
        );
    }

    #[test]
    fn unique_lines_print_results_formats_single_line_without_trailing_newline() {
        let unique_lines = UniqueLines {
            lines: vec!["only unique line".to_string()],
        };

        assert_eq!(unique_lines.print_results(), "only unique line");
    }

    #[test]
    fn unique_lines_print_results_returns_empty_string_for_no_lines() {
        let unique_lines = UniqueLines { lines: Vec::new() };

        assert_eq!(unique_lines.print_results(), "");
    }
}
