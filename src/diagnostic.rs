/// Half-open UTF-8 byte offsets. Synthetic tokens use empty ranges.
pub type Span = std::ops::Range<usize>;

#[derive(Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: &'static str,
    pub message: String,
    pub span: Span,
}

impl Diagnostic {
    pub fn new(code: &'static str, message: impl Into<String>, span: Span) -> Self {
        Self {
            code,
            message: message.into(),
            span,
        }
    }

    pub fn render(&self, name: &str, source: &str, color: bool) -> String {
        let start = source.floor_char_boundary(self.span.start);
        let before = &source[..start];
        let number = before.matches('\n').count() + 1;
        let line_start = before.rfind('\n').map_or(0, |i| i + 1);
        let line = source[line_start..].split('\n').next().unwrap();
        let line = line.strip_suffix('\r').unwrap_or(line);
        let column = source[line_start..start].chars().count() + 1;
        let end = source.floor_char_boundary(self.span.end).max(start);

        let mut expanded = String::new();
        let mut width = 0;
        let mut padding = 0;
        let mut underline = 0;
        for (i, ch) in line.char_indices() {
            let size = if ch == '\t' { 4 - width % 4 } else { 1 };
            if ch == '\t' {
                expanded.push_str(&" ".repeat(size));
            } else {
                expanded.push(ch);
            }
            if line_start + i < start {
                padding += size;
            } else if line_start + i < end {
                underline += size;
            }
            width += size;
        }

        let (red, dim, reset) = if color {
            ("\x1b[1;31m", "\x1b[2m", "\x1b[0m")
        } else {
            ("", "", "")
        };
        let indent = " ".repeat(number.to_string().len());
        let gutter = format!("{dim}{indent} |{reset}");
        let spaces = " ".repeat(padding);
        let carets = "^".repeat(underline.max(1));
        format!(
            "{red}error[{}]{reset}: {}\n\
            {indent}{dim}--> {name}:{number}:{column}{reset}\n\
            {gutter}\n\
            {dim}{number} |{reset} {expanded}\n\
            {gutter} {spaces}{red}{carets}{reset}",
            self.code, self.message
        )
    }
}

pub(crate) fn quote(text: &str) -> String {
    let mut result = String::from("\"");
    for ch in text.chars() {
        match ch {
            '\x07' => result.push_str("\\a"),
            '\x08' => result.push_str("\\b"),
            '\x0b' => result.push_str("\\v"),
            '\x0c' => result.push_str("\\f"),
            '\t' | '\r' | '\n' | '"' | '\\' => result.extend(ch.escape_debug()),
            ch if ch.is_ascii_control() => result.push_str(&format!("\\x{:02x}", ch as u32)),
            // Keep combining marks visible, but escape whitespace and formatting controls.
            ch if ch != ' '
                && (ch.is_whitespace()
                    || ch.is_control()
                    || matches!(ch, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' |
                    '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..)) =>
            {
                if ch as u32 <= 0xffff {
                    result.push_str(&format!("\\u{:04x}", ch as u32));
                } else {
                    result.push_str(&format!("\\U{:08x}", ch as u32));
                }
            }
            _ => result.push(ch),
        }
    }
    result.push('"');
    result
}
