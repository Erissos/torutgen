//! Bounded lexical coloring. Compilation and diagnostics still use the actual Rhai sandbox.
use egui::{Color32, FontId, TextFormat, text::LayoutJob};
pub(super) fn highlight(source: &str, plain: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let bytes = source.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let start = index;
        let mut color = plain;
        if job.sections.len() >= 8191 {
            index = bytes.len();
        } else if source[index..].starts_with("//") {
            index = source[index..]
                .find('\n')
                .map_or(bytes.len(), |n| index + n);
            color = Color32::from_rgb(167, 195, 170);
        } else if source[index..].starts_with("/*") {
            index += 2;
            let mut depth = 1;
            while index < bytes.len() && depth > 0 {
                if source[index..].starts_with("/*") {
                    depth += 1;
                    index += 2;
                } else if source[index..].starts_with("*/") {
                    depth -= 1;
                    index += 2;
                } else {
                    index += source[index..].chars().next().unwrap().len_utf8();
                }
            }
            color = Color32::from_rgb(167, 195, 170);
        } else if matches!(bytes[index], b'"' | b'\'') {
            let quote = bytes[index];
            index += 1;
            while index < bytes.len() {
                if bytes[index] == b'\\' {
                    index += 1;
                    if index < bytes.len() {
                        index += source[index..].chars().next().unwrap().len_utf8();
                    }
                } else if bytes[index] == quote {
                    index += 1;
                    break;
                } else {
                    index += source[index..].chars().next().unwrap().len_utf8();
                }
            }
            color = Color32::from_rgb(232, 206, 145);
        } else {
            let first = source[index..].chars().next().unwrap();
            index += first.len_utf8();
            if first.is_alphanumeric() || first == '_' {
                while index < bytes.len() {
                    let c = source[index..].chars().next().unwrap();
                    if !c.is_alphanumeric() && c != '_' {
                        break;
                    }
                    index += c.len_utf8();
                }
                if first.is_ascii_digit() {
                    color = Color32::from_rgb(171, 211, 246);
                } else if matches!(
                    &source[start..index],
                    "fn" | "let"
                        | "const"
                        | "return"
                        | "if"
                        | "else"
                        | "for"
                        | "in"
                        | "while"
                        | "loop"
                        | "break"
                        | "continue"
                        | "true"
                        | "false"
                        | "try"
                        | "catch"
                        | "throw"
                        | "switch"
                ) {
                    color = Color32::from_rgb(207, 180, 247);
                }
            }
        }
        job.append(
            &source[start..index],
            0.,
            TextFormat {
                font_id: FontId::monospace(14.),
                color,
                ..Default::default()
            },
        );
    }
    job
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coloring_preserves_unicode_crlf_and_unterminated_tokens_with_bounded_sections() {
        for source in [
            "fn tick(ctx) { // Türkçe 🦀\r\n let ad = \"kaçış \\\" içerir\"; /* iç /* iç */ son */ }",
            "let ö = '🦀",
            "/* açık yorum",
        ] {
            let job = highlight(source, Color32::WHITE);
            assert_eq!(job.text, source);
            assert_eq!(
                job.sections
                    .iter()
                    .map(|s| &job.text[s.byte_range.start.0..s.byte_range.end.0])
                    .collect::<String>(),
                source
            );
            assert!(
                job.sections
                    .iter()
                    .any(|s| s.format.color != Color32::WHITE)
            );
        }
        let source = "+ ".repeat(64000);
        let job = highlight(&source, Color32::WHITE);
        assert_eq!(job.text, source);
        assert!(job.sections.len() <= 8192);
    }
}
