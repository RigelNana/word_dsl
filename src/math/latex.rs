use super::ast::{
    FractionKind, MathAtomKind, MathExpr, MathGroupCharKind, MathNode, MathStyle,
    NaryLimitPlacement,
};
use super::symbols::LatexCommand;

const MAX_MATH_DEPTH: usize = 128;

/// A syntax error reported while parsing a LaTeX math expression.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct MathParseError {
    start: usize,
    end: usize,
    message: String,
}

impl MathParseError {
    pub(crate) fn new(start: usize, end: usize, message: impl Into<String>) -> Self {
        Self {
            start,
            end: end.max(start),
            message: message.into(),
        }
    }

    pub(crate) const fn start(&self) -> usize {
        self.start
    }

    pub(crate) const fn end(&self) -> usize {
        self.end
    }

    pub(crate) fn message(&self) -> &str {
        &self.message
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum StopCondition {
    Eof,
    ClosingBrace,
    RightCommand,
    EnvironmentEnd,
    NaryBodyBoundary,
}

/// Pure-Rust recursive-descent parser translating LaTeX math syntax into [`MathExpr`].
pub(crate) struct LatexMathParser<'a> {
    input: &'a str,
    cursor: usize,
    depth: usize,
}

impl<'a> LatexMathParser<'a> {
    pub(crate) fn parse(input: &'a str) -> Result<MathExpr, MathParseError> {
        let mut parser = Self {
            input,
            cursor: 0,
            depth: 0,
        };
        let expr = parser.parse_sequence(StopCondition::Eof)?;
        if expr.is_empty() {
            return Err(MathParseError::new(
                0,
                input.len(),
                "math expression cannot be empty",
            ));
        }
        Ok(expr)
    }

    fn remaining(&self) -> &'a str {
        &self.input[self.cursor..]
    }

    fn peek_char(&self) -> Option<char> {
        self.remaining().chars().next()
    }

    fn next_char(&mut self) -> Option<char> {
        let ch = self.peek_char()?;
        self.cursor += ch.len_utf8();
        Some(ch)
    }

    fn skip_whitespace(&mut self) {
        while let Some(ch) = self.peek_char() {
            if ch.is_whitespace() {
                self.cursor += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn enter_nested(&mut self, pos: usize) -> Result<(), MathParseError> {
        self.depth += 1;
        if self.depth > MAX_MATH_DEPTH {
            return Err(MathParseError::new(
                pos,
                pos,
                "math expression exceeds maximum nesting depth",
            ));
        }
        Ok(())
    }

    fn leave_nested(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    fn peek_command_name(&self) -> Option<(&'a str, usize)> {
        let rest = self.remaining();
        let after_slash = rest.strip_prefix('\\')?;
        let mut chars = after_slash.chars();
        let first = chars.next()?;
        if first.is_ascii_alphabetic() {
            let mut end = first.len_utf8();
            for ch in chars {
                if ch.is_ascii_alphabetic() {
                    end += ch.len_utf8();
                } else {
                    break;
                }
            }
            Some((&after_slash[..end], 1 + end))
        } else {
            let len = first.len_utf8();
            Some((&after_slash[..len], 1 + len))
        }
    }

    fn at_stop(&self, stop: StopCondition) -> bool {
        let Some(ch) = self.peek_char() else {
            return true;
        };
        match stop {
            StopCondition::Eof => false,
            StopCondition::ClosingBrace => ch == '}',
            StopCondition::RightCommand => {
                matches!(self.peek_command_name(), Some(("right", _)))
            }
            StopCondition::EnvironmentEnd => {
                ch == '&' || matches!(self.peek_command_name(), Some(("\\" | "end", _)))
            }
            StopCondition::NaryBodyBoundary => {
                if matches!(ch, '}' | ')' | ']' | '=' | '<' | '>' | ',' | ';' | '&') {
                    return true;
                }
                if let Some((cmd, _)) = self.peek_command_name() {
                    return matches!(
                        cmd,
                        "\\" | "right"
                            | "end"
                            | "leq"
                            | "le"
                            | "geq"
                            | "ge"
                            | "neq"
                            | "ne"
                            | "approx"
                            | "equiv"
                            | "sim"
                            | "simeq"
                            | "cong"
                            | "propto"
                            | "in"
                            | "notin"
                            | "subset"
                            | "supset"
                            | "subseteq"
                            | "supseteq"
                            | "to"
                            | "rightarrow"
                            | "leftarrow"
                            | "leftrightarrow"
                            | "Rightarrow"
                            | "Leftarrow"
                            | "Leftrightarrow"
                            | "implies"
                            | "iff"
                            | "mapsto"
                    );
                }
                false
            }
        }
    }

    fn parse_sequence(&mut self, stop: StopCondition) -> Result<MathExpr, MathParseError> {
        let mut nodes = Vec::new();
        loop {
            self.skip_whitespace();
            if self.at_stop(stop) {
                break;
            }
            let start = self.cursor;
            let Some(ch) = self.peek_char() else {
                break;
            };
            if ch == '}' {
                return Err(MathParseError::new(
                    start,
                    start + 1,
                    "unexpected closing `}` in math expression",
                ));
            }
            if ch == '&' {
                self.cursor += 1;
                nodes.push(MathNode::AlignMarker);
                continue;
            }
            if let Some(node) = self.parse_scripted_atom()? {
                nodes.push(node);
            }
        }
        Ok(MathExpr::new(nodes))
    }

    fn parse_scripted_atom(&mut self) -> Result<Option<MathNode>, MathParseError> {
        self.skip_whitespace();
        let start = self.cursor;
        let Some(ch) = self.peek_char() else {
            return Ok(None);
        };

        // Bare leading `_` or `^` without a base (e.g., `^2` or `_0`): use an empty base.
        if ch == '_' || ch == '^' {
            let (sub, sup) = self.parse_scripts(false)?;
            return Ok(Some(MathNode::Script {
                base: MathExpr::empty(),
                subscript: sub,
                superscript: sup,
            }));
        }

        let Some(atom) = self.parse_primary()? else {
            return Ok(None);
        };

        // Check if this is an overbrace/underbrace that accepts an attached ^/_ annotation.
        if let MathNode::GroupChar {
            kind,
            body,
            annotation: None,
        } = atom
        {
            self.skip_whitespace();
            let wants_sup = kind == MathGroupCharKind::Overbrace && self.peek_char() == Some('^');
            let wants_sub = kind == MathGroupCharKind::Underbrace && self.peek_char() == Some('_');
            if wants_sup || wants_sub {
                self.cursor += 1;
                let note = self.parse_required_arg(start)?;
                return Ok(Some(MathNode::GroupChar {
                    kind,
                    body,
                    annotation: Some(note),
                }));
            }
            return Ok(Some(MathNode::GroupChar {
                kind,
                body,
                annotation: None,
            }));
        }

        // Parse any trailing primes (`'`), subscripts (`_`), and superscripts (`^`).
        let (sub, sup) = self.parse_scripts(true)?;
        if sub.is_none() && sup.is_none() {
            return Ok(Some(atom));
        }

        // Convert limit-taking named functions (`\lim_{x \to 0}`, `\max_x`) into `Limit`.
        if let MathNode::Atom {
            ref text,
            kind: MathAtomKind::Operator,
            style: MathStyle::Roman,
        } = atom
            && Self::is_limit_function_name(text)
            && sup.is_none()
            && let Some(limit) = sub
        {
            return Ok(Some(MathNode::Limit {
                base: MathExpr::single(atom),
                limit,
                is_upper: false,
            }));
        }

        let base = match atom {
            MathNode::Group(expr) => expr,
            other => MathExpr::single(other),
        };
        Ok(Some(MathNode::Script {
            base,
            subscript: sub,
            superscript: sup,
        }))
    }

    fn is_limit_function_name(name: &str) -> bool {
        matches!(
            name,
            "lim" | "lim sup" | "lim inf" | "max" | "min" | "sup" | "inf" | "arg max" | "arg min"
        )
    }

    fn parse_scripts(
        &mut self,
        allow_primes: bool,
    ) -> Result<(Option<MathExpr>, Option<MathExpr>), MathParseError> {
        let mut subscript: Option<MathExpr> = None;
        let mut superscript: Option<MathExpr> = None;

        loop {
            self.skip_whitespace();
            let pos = self.cursor;
            match self.peek_char() {
                Some('\'') if allow_primes => {
                    let mut primes = String::new();
                    while self.peek_char() == Some('\'') {
                        self.cursor += 1;
                        primes.push('\u{2032}'); // ′
                    }
                    let prime_node = MathNode::Atom {
                        text: primes,
                        kind: MathAtomKind::Operator,
                        style: MathStyle::Roman,
                    };
                    if let Some(existing) = superscript.as_mut() {
                        let mut nodes = existing.clone().into_nodes();
                        nodes.push(prime_node);
                        *existing = MathExpr::new(nodes);
                    } else {
                        superscript = Some(MathExpr::single(prime_node));
                    }
                }
                Some('_') => {
                    self.cursor += 1;
                    if subscript.is_some() {
                        return Err(MathParseError::new(
                            pos,
                            pos + 1,
                            "double subscript is not allowed; group with `{...}`",
                        ));
                    }
                    subscript = Some(self.parse_required_arg(pos)?);
                }
                Some('^') => {
                    self.cursor += 1;
                    if superscript.is_some() {
                        return Err(MathParseError::new(
                            pos,
                            pos + 1,
                            "double superscript is not allowed; group with `{...}`",
                        ));
                    }
                    superscript = Some(self.parse_required_arg(pos)?);
                }
                _ => break,
            }
        }
        Ok((subscript, superscript))
    }

    fn parse_primary(&mut self) -> Result<Option<MathNode>, MathParseError> {
        self.skip_whitespace();
        let start = self.cursor;
        let Some(ch) = self.peek_char() else {
            return Ok(None);
        };

        if ch == '{' {
            let group = self.parse_braced_group()?;
            return Ok(Some(MathNode::Group(group)));
        }

        if ch == '\\' {
            return self.parse_command();
        }

        // Numbers: collect consecutive ASCII digits (and decimal point followed by a digit).
        if ch.is_ascii_digit() {
            while let Some(c) = self.peek_char() {
                let is_decimal_dot = c == '.'
                    && self
                        .remaining()
                        .as_bytes()
                        .get(1)
                        .is_some_and(u8::is_ascii_digit);
                if c.is_ascii_digit() || is_decimal_dot {
                    self.cursor += 1;
                } else {
                    break;
                }
            }
            return Ok(Some(MathNode::Atom {
                text: self.input[start..self.cursor].to_owned(),
                kind: MathAtomKind::Number,
                style: MathStyle::Roman,
            }));
        }

        // Consume single character.
        self.next_char();
        let node = match ch {
            '-' => MathNode::Atom {
                text: "\u{2212}".to_owned(), // Unicode minus sign −
                kind: MathAtomKind::Operator,
                style: MathStyle::Roman,
            },
            '+' | '=' | '<' | '>' | '*' | '%' | '/' => MathNode::Atom {
                text: ch.to_string(),
                kind: MathAtomKind::Operator,
                style: MathStyle::Roman,
            },
            '(' | ')' | '[' | ']' | '|' => MathNode::Atom {
                text: ch.to_string(),
                kind: MathAtomKind::Delimiter,
                style: MathStyle::Roman,
            },
            ',' | ';' | ':' | '!' | '.' => MathNode::Atom {
                text: ch.to_string(),
                kind: MathAtomKind::Punctuation,
                style: MathStyle::Roman,
            },
            c if c.is_ascii_alphabetic() => MathNode::Atom {
                text: c.to_string(),
                kind: MathAtomKind::Identifier,
                style: MathStyle::Default,
            },
            c if Self::is_unicode_lowercase_greek(c) => MathNode::Atom {
                text: c.to_string(),
                kind: MathAtomKind::Identifier,
                style: MathStyle::Default,
            },
            c => MathNode::Atom {
                text: c.to_string(),
                kind: MathAtomKind::Operator,
                style: MathStyle::Roman,
            },
        };
        Ok(Some(node))
    }

    fn is_unicode_lowercase_greek(ch: char) -> bool {
        matches!(
            ch,
            '\u{03B1}'
                ..='\u{03C9}' | '\u{03D1}' | '\u{03D5}' | '\u{03D6}' | '\u{03F1}' | '\u{03F5}'
        )
    }

    fn parse_braced_group(&mut self) -> Result<MathExpr, MathParseError> {
        let start = self.cursor;
        if self.peek_char() != Some('{') {
            return Err(MathParseError::new(
                start,
                start,
                "expected `{` in math expression",
            ));
        }
        self.cursor += 1;
        self.enter_nested(start)?;
        let inner = self.parse_sequence(StopCondition::ClosingBrace);
        self.leave_nested();
        let inner = inner?;
        if self.peek_char() != Some('}') {
            return Err(MathParseError::new(
                start,
                self.cursor,
                "unclosed `{` in math expression",
            ));
        }
        self.cursor += 1;
        Ok(inner)
    }

    fn parse_required_arg(&mut self, cmd_pos: usize) -> Result<MathExpr, MathParseError> {
        self.skip_whitespace();
        if self.peek_char() == Some('{') {
            return self.parse_braced_group();
        }
        if self.peek_char().is_none() || self.peek_char() == Some('}') {
            return Err(MathParseError::new(
                cmd_pos,
                self.cursor,
                "missing required math argument",
            ));
        }
        self.enter_nested(cmd_pos)?;
        let atom = self.parse_primary();
        self.leave_nested();
        match atom? {
            Some(MathNode::Group(expr)) => Ok(expr),
            Some(node) => Ok(MathExpr::single(node)),
            None => Err(MathParseError::new(
                cmd_pos,
                self.cursor,
                "missing required math argument",
            )),
        }
    }

    fn parse_optional_bracket_arg(&mut self) -> Result<Option<MathExpr>, MathParseError> {
        self.skip_whitespace();
        if self.peek_char() != Some('[') {
            return Ok(None);
        }
        let start = self.cursor;
        self.cursor += 1;
        self.enter_nested(start)?;
        let mut nodes = Vec::new();
        loop {
            self.skip_whitespace();
            match self.peek_char() {
                None => {
                    self.leave_nested();
                    return Err(MathParseError::new(
                        start,
                        self.cursor,
                        "unclosed `[` in optional math argument",
                    ));
                }
                Some(']') => {
                    self.cursor += 1;
                    break;
                }
                Some(_) => {
                    if let Some(node) = self.parse_scripted_atom()? {
                        nodes.push(node);
                    }
                }
            }
        }
        self.leave_nested();
        Ok(Some(MathExpr::new(nodes)))
    }

    fn parse_command(&mut self) -> Result<Option<MathNode>, MathParseError> {
        let start = self.cursor;
        let Some((name, len)) = self.peek_command_name() else {
            return Err(MathParseError::new(
                start,
                start + 1,
                "dangling `\\` at end of math expression",
            ));
        };
        if name == "\\" {
            return Err(MathParseError::new(
                start,
                start + len,
                "line break `\\\\` is only valid inside a matrix, cases, or aligned environment",
            ));
        }
        self.cursor += len;

        let Some(command) = LatexCommand::lookup(name) else {
            return Err(MathParseError::new(
                start,
                self.cursor,
                format!("unknown LaTeX math command `\\{name}`"),
            ));
        };

        match command {
            LatexCommand::Symbol { text, kind, style } => {
                if text.is_empty() {
                    return Ok(None);
                }
                Ok(Some(MathNode::Atom {
                    text: text.to_owned(),
                    kind,
                    style,
                }))
            }
            LatexCommand::StyleHint => Ok(None),
            LatexCommand::Limits | LatexCommand::NoLimits => Err(MathParseError::new(
                start,
                self.cursor,
                format!("`\\{name}` must immediately follow a big operator or limit command"),
            )),
            LatexCommand::Right => Err(MathParseError::new(
                start,
                self.cursor,
                "unexpected `\\right` without matching `\\left`",
            )),
            LatexCommand::End => Err(MathParseError::new(
                start,
                self.cursor,
                "unexpected `\\end` without matching `\\begin`",
            )),
            LatexCommand::Frac => {
                let numerator = self.parse_required_arg(start)?;
                let denominator = self.parse_required_arg(start)?;
                Ok(Some(MathNode::Fraction {
                    numerator,
                    denominator,
                    kind: FractionKind::Bar,
                }))
            }
            LatexCommand::SkewedFrac => {
                let numerator = self.parse_required_arg(start)?;
                let denominator = self.parse_required_arg(start)?;
                Ok(Some(MathNode::Fraction {
                    numerator,
                    denominator,
                    kind: FractionKind::Skewed,
                }))
            }
            LatexCommand::Binom => {
                let numerator = self.parse_required_arg(start)?;
                let denominator = self.parse_required_arg(start)?;
                let frac = MathNode::Fraction {
                    numerator,
                    denominator,
                    kind: FractionKind::NoBar,
                };
                Ok(Some(MathNode::Delimiter {
                    open: Some("(".to_owned()),
                    close: Some(")".to_owned()),
                    body: MathExpr::single(frac),
                }))
            }
            LatexCommand::Sqrt => {
                let degree = self.parse_optional_bracket_arg()?;
                let radicand = self.parse_required_arg(start)?;
                Ok(Some(MathNode::Radical { radicand, degree }))
            }
            LatexCommand::Text => {
                let text = self.parse_raw_text_arg(start)?;
                Ok(Some(MathNode::Atom {
                    text,
                    kind: MathAtomKind::Text,
                    style: MathStyle::Text,
                }))
            }
            LatexCommand::OperatorName => {
                let text = self.parse_raw_text_arg(start)?;
                Ok(Some(MathNode::Atom {
                    text,
                    kind: MathAtomKind::Operator,
                    style: MathStyle::Roman,
                }))
            }
            LatexCommand::Style(style) => {
                let inner = self.parse_required_arg(start)?;
                Ok(Some(MathNode::Group(Self::apply_style(inner, style))))
            }
            LatexCommand::Accent(kind) => {
                let body = self.parse_required_arg(start)?;
                Ok(Some(MathNode::Accent { kind, body }))
            }
            LatexCommand::Bar(position) => {
                let body = self.parse_required_arg(start)?;
                Ok(Some(MathNode::Bar { position, body }))
            }
            LatexCommand::GroupChar(kind) => {
                let body = self.parse_required_arg(start)?;
                Ok(Some(MathNode::GroupChar {
                    kind,
                    body,
                    annotation: None,
                }))
            }
            LatexCommand::Overset => {
                let top = self.parse_required_arg(start)?;
                let base = self.parse_required_arg(start)?;
                Ok(Some(MathNode::Limit {
                    base,
                    limit: top,
                    is_upper: true,
                }))
            }
            LatexCommand::Undersets => {
                let bottom = self.parse_required_arg(start)?;
                let base = self.parse_required_arg(start)?;
                Ok(Some(MathNode::Limit {
                    base,
                    limit: bottom,
                    is_upper: false,
                }))
            }
            LatexCommand::Boxed => {
                let inner = self.parse_required_arg(start)?;
                Ok(Some(MathNode::Boxed(inner)))
            }
            LatexCommand::BigDelimiter => {
                let delim = self.parse_delimiter_token(start)?;
                Ok(delim.map(|text| MathNode::Atom {
                    text,
                    kind: MathAtomKind::Delimiter,
                    style: MathStyle::Roman,
                }))
            }
            LatexCommand::Left => self.parse_left_right(start).map(Some),
            LatexCommand::Begin => self.parse_environment(start).map(Some),
            LatexCommand::Nary(kind) => self.parse_nary(kind, start).map(Some),
            LatexCommand::NamedFunction {
                name: mut func_name,
                mut takes_limits,
            } => {
                // Combine `\arg\min`, `\arg\max`, `\arg\,\min`, `\arg\,\max` into a single
                // limit-taking operator so subscripts center cleanly underneath `arg min`.
                if func_name == "arg" {
                    let saved = self.cursor;
                    self.skip_whitespace();
                    if matches!(self.peek_command_name(), Some((",", len)) if len == 2) {
                        self.cursor += 2;
                        self.skip_whitespace();
                    }
                    match self.peek_command_name() {
                        Some(("min", len)) => {
                            self.cursor += len;
                            func_name = "arg min";
                            takes_limits = true;
                        }
                        Some(("max", len)) => {
                            self.cursor += len;
                            func_name = "arg max";
                            takes_limits = true;
                        }
                        _ => {
                            self.cursor = saved;
                        }
                    }
                }
                // Consume optional `\limits` / `\nolimits` right after limit-taking function.
                let mut force_nolimits = false;
                if takes_limits {
                    self.skip_whitespace();
                    if let Some((mod_cmd, mod_len)) = self.peek_command_name() {
                        if mod_cmd == "limits" {
                            self.cursor += mod_len;
                        } else if mod_cmd == "nolimits" {
                            self.cursor += mod_len;
                            force_nolimits = true;
                        }
                    }
                }
                let kind = if force_nolimits {
                    MathAtomKind::Identifier
                } else {
                    MathAtomKind::Operator
                };
                let fn_atom = MathNode::Atom {
                    text: func_name.to_owned(),
                    kind,
                    style: MathStyle::Roman,
                };
                // If followed immediately by `\left ... \right` or a simple variable argument
                // (without trailing scripts on the function name itself), emit `<m:func>` so
                // Word/WPS applies proper mathematical function-argument spacing (`sin x`).
                if !takes_limits {
                    self.skip_whitespace();
                    let next_is_func_arg = matches!(self.peek_command_name(), Some(("left", _)))
                        || self.peek_char().is_some_and(|ch| ch.is_ascii_alphabetic());
                    if next_is_func_arg {
                        let Some(arg) = self.parse_scripted_atom()? else {
                            return Ok(Some(fn_atom));
                        };
                        return Ok(Some(MathNode::Function {
                            name: MathExpr::single(fn_atom),
                            argument: MathExpr::single(arg),
                        }));
                    }
                }
                Ok(Some(fn_atom))
            }
        }
    }

    fn parse_nary(
        &mut self,
        kind: super::ast::NaryKind,
        start: usize,
    ) -> Result<MathNode, MathParseError> {
        let mut limits = NaryLimitPlacement::Default;
        self.skip_whitespace();
        if let Some((cmd, len)) = self.peek_command_name() {
            if cmd == "limits" {
                self.cursor += len;
                limits = NaryLimitPlacement::UnderOver;
            } else if cmd == "nolimits" {
                self.cursor += len;
                limits = NaryLimitPlacement::SubSup;
            }
        }

        let (subscript, superscript) = self.parse_scripts(false)?;

        self.enter_nested(start)?;
        let body = self.parse_sequence(StopCondition::NaryBodyBoundary);
        self.leave_nested();
        let body = body?;

        Ok(MathNode::Nary {
            kind,
            subscript,
            superscript,
            body,
            limits,
        })
    }

    fn parse_left_right(&mut self, start: usize) -> Result<MathNode, MathParseError> {
        let open = self.parse_delimiter_token(start)?;
        self.enter_nested(start)?;
        let body = self.parse_sequence(StopCondition::RightCommand);
        self.leave_nested();
        let body = body?;

        self.skip_whitespace();
        let right_pos = self.cursor;
        let Some(("right", len)) = self.peek_command_name() else {
            return Err(MathParseError::new(
                start,
                self.cursor,
                "unclosed `\\left`: expected matching `\\right`",
            ));
        };
        self.cursor += len;
        let close = self.parse_delimiter_token(right_pos)?;

        Ok(MathNode::Delimiter { open, close, body })
    }

    fn parse_delimiter_token(&mut self, cmd_pos: usize) -> Result<Option<String>, MathParseError> {
        self.skip_whitespace();
        let pos = self.cursor;
        if let Some((cmd, len)) = self.peek_command_name() {
            if let Some(resolved) = LatexCommand::delimiter_text(cmd) {
                self.cursor += len;
                return Ok(resolved.map(str::to_owned));
            }
            return Err(MathParseError::new(
                pos,
                pos + len,
                format!("`\\{cmd}` is not a valid delimiter"),
            ));
        }
        let Some(ch) = self.peek_char() else {
            return Err(MathParseError::new(
                cmd_pos,
                self.cursor,
                "expected delimiter after `\\left` or `\\right`",
            ));
        };
        let mut buf = [0u8; 4];
        let s = ch.encode_utf8(&mut buf);
        if let Some(resolved) = LatexCommand::delimiter_text(s) {
            self.cursor += ch.len_utf8();
            return Ok(resolved.map(str::to_owned));
        }
        Err(MathParseError::new(
            pos,
            pos + ch.len_utf8(),
            format!("`{ch}` is not a valid delimiter"),
        ))
    }

    fn parse_raw_text_arg(&mut self, cmd_pos: usize) -> Result<String, MathParseError> {
        self.skip_whitespace();
        let start = self.cursor;
        if self.peek_char() != Some('{') {
            return Err(MathParseError::new(
                cmd_pos,
                self.cursor,
                "expected `{...}` text argument",
            ));
        }
        self.cursor += 1;
        let mut out = String::new();
        let mut depth = 1_usize;
        while let Some(ch) = self.next_char() {
            match ch {
                '\\' => {
                    if let Some(escaped) = self.next_char() {
                        out.push(escaped);
                    }
                }
                '{' => {
                    depth += 1;
                    out.push('{');
                }
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(out);
                    }
                    out.push('}');
                }
                other => out.push(other),
            }
        }
        Err(MathParseError::new(
            start,
            self.cursor,
            "unclosed `{` in text argument",
        ))
    }

    fn parse_environment(&mut self, start: usize) -> Result<MathNode, MathParseError> {
        let env_name = self.parse_raw_text_arg(start)?;
        let env_name = env_name.trim().to_owned();
        enum EnvKind {
            Matrix {
                open: Option<&'static str>,
                close: Option<&'static str>,
            },
            Cases,
            Aligned,
        }
        let kind = match env_name.as_str() {
            "matrix" | "smallmatrix" => EnvKind::Matrix {
                open: None,
                close: None,
            },
            "pmatrix" => EnvKind::Matrix {
                open: Some("("),
                close: Some(")"),
            },
            "bmatrix" => EnvKind::Matrix {
                open: Some("["),
                close: Some("]"),
            },
            "Bmatrix" => EnvKind::Matrix {
                open: Some("{"),
                close: Some("}"),
            },
            "vmatrix" => EnvKind::Matrix {
                open: Some("|"),
                close: Some("|"),
            },
            "Vmatrix" => EnvKind::Matrix {
                open: Some("\u{2016}"),
                close: Some("\u{2016}"),
            },
            "cases" => EnvKind::Cases,
            "aligned" | "align" | "align*" | "gathered" | "gather" | "gather*" | "split" => {
                EnvKind::Aligned
            }
            _ => {
                return Err(MathParseError::new(
                    start,
                    self.cursor,
                    format!("unsupported LaTeX math environment `{env_name}`"),
                ));
            }
        };

        self.enter_nested(start)?;
        let result = match kind {
            EnvKind::Matrix { open, close } => {
                let rows = self.parse_grid_rows(&env_name, start)?;
                Ok(MathNode::Matrix {
                    rows,
                    open: open.map(str::to_owned),
                    close: close.map(str::to_owned),
                })
            }
            EnvKind::Cases => {
                let rows = self.parse_grid_rows(&env_name, start)?;
                Ok(MathNode::Cases { rows })
            }
            EnvKind::Aligned => {
                let rows = self.parse_aligned_rows(&env_name, start)?;
                Ok(MathNode::Aligned { rows })
            }
        };
        self.leave_nested();
        result
    }

    fn parse_grid_rows(
        &mut self,
        env_name: &str,
        start: usize,
    ) -> Result<Vec<Vec<MathExpr>>, MathParseError> {
        let mut rows: Vec<Vec<MathExpr>> = Vec::new();
        let mut current_row: Vec<MathExpr> = Vec::new();
        loop {
            let cell = self.parse_sequence(StopCondition::EnvironmentEnd)?;
            current_row.push(cell);
            self.skip_whitespace();
            if self.peek_char() == Some('&') {
                self.cursor += 1;
                continue;
            }
            if let Some(("\\", len)) = self.peek_command_name() {
                self.cursor += len;
                // Optional spacing arg `\\[6pt]` ignored gracefully.
                let _ = self.parse_optional_bracket_arg()?;
                rows.push(std::mem::take(&mut current_row));
                self.skip_whitespace();
                if matches!(self.peek_command_name(), Some(("end", _))) {
                    self.consume_matching_end(env_name, start)?;
                    break;
                }
                continue;
            }
            if matches!(self.peek_command_name(), Some(("end", _))) {
                rows.push(current_row);
                self.consume_matching_end(env_name, start)?;
                break;
            }
            return Err(MathParseError::new(
                start,
                self.cursor,
                format!("unclosed environment `\\begin{{{env_name}}}`"),
            ));
        }
        Ok(rows)
    }

    fn parse_aligned_rows(
        &mut self,
        env_name: &str,
        start: usize,
    ) -> Result<Vec<MathExpr>, MathParseError> {
        let mut rows: Vec<MathExpr> = Vec::new();
        let mut current_nodes: Vec<MathNode> = Vec::new();
        loop {
            let chunk = self.parse_sequence(StopCondition::EnvironmentEnd)?;
            current_nodes.extend(chunk.into_nodes());
            self.skip_whitespace();
            if self.peek_char() == Some('&') {
                self.cursor += 1;
                current_nodes.push(MathNode::AlignMarker);
                continue;
            }
            if let Some(("\\", len)) = self.peek_command_name() {
                self.cursor += len;
                let _ = self.parse_optional_bracket_arg()?;
                rows.push(MathExpr::new(std::mem::take(&mut current_nodes)));
                self.skip_whitespace();
                if matches!(self.peek_command_name(), Some(("end", _))) {
                    self.consume_matching_end(env_name, start)?;
                    break;
                }
                continue;
            }
            if matches!(self.peek_command_name(), Some(("end", _))) {
                rows.push(MathExpr::new(current_nodes));
                self.consume_matching_end(env_name, start)?;
                break;
            }
            return Err(MathParseError::new(
                start,
                self.cursor,
                format!("unclosed environment `\\begin{{{env_name}}}`"),
            ));
        }
        Ok(rows)
    }

    fn consume_matching_end(&mut self, expected: &str, start: usize) -> Result<(), MathParseError> {
        let end_pos = self.cursor;
        let Some(("end", len)) = self.peek_command_name() else {
            return Err(MathParseError::new(
                start,
                self.cursor,
                format!("expected `\\end{{{expected}}}`"),
            ));
        };
        self.cursor += len;
        let found = self.parse_raw_text_arg(end_pos)?;
        if found.trim() != expected {
            return Err(MathParseError::new(
                end_pos,
                self.cursor,
                format!(
                    "mismatched environment: expected `\\end{{{expected}}}`, found `\\end{{{found}}}`"
                ),
            ));
        }
        Ok(())
    }

    fn apply_style(expr: MathExpr, style: MathStyle) -> MathExpr {
        let nodes = expr
            .into_nodes()
            .into_iter()
            .map(|node| match node {
                MathNode::Atom { text, kind, .. } => MathNode::Atom { text, kind, style },
                MathNode::Group(inner) => MathNode::Group(Self::apply_style(inner, style)),
                MathNode::Script {
                    base,
                    subscript,
                    superscript,
                } => MathNode::Script {
                    base: Self::apply_style(base, style),
                    subscript,
                    superscript,
                },
                MathNode::Accent { kind, body } => MathNode::Accent {
                    kind,
                    body: Self::apply_style(body, style),
                },
                MathNode::Bar { position, body } => MathNode::Bar {
                    position,
                    body: Self::apply_style(body, style),
                },
                other => other,
            })
            .collect();
        MathExpr::new(nodes)
    }
}
