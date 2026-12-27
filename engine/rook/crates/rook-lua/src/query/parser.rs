//! Parsing selectors into compound filters, combinators and pseudo-classes.

use super::*;

impl Query {
    pub(super) fn parse(text: &str) -> Result<Self, SelectorError> {
        let mut p = Parser {
            text,
            pos: 0,
            depth: 0,
        };
        let selectors = p.parse_list()?;
        p.skip_ws();
        if !p.at_end() {
            return Err(format!("unexpected '{}'", p.peek().unwrap_or(' ')).into());
        }
        Ok(Self { selectors })
    }
}

struct Parser<'a> {
    text: &'a str,
    pos: usize,
    depth: usize,
}

impl Parser<'_> {
    fn at_end(&self) -> bool {
        self.pos >= self.text.len()
    }

    fn peek(&self) -> Option<char> {
        self.text[self.pos..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    fn skip_ws(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.bump();
        }
    }

    fn expect(&mut self, wanted: char) -> Result<(), String> {
        self.skip_ws();
        match self.bump() {
            Some(c) if c == wanted => Ok(()),
            _ => Err(format!("expected '{wanted}'")),
        }
    }

    fn parse_list(&mut self) -> Result<Vec<Selector>, SelectorError> {
        // Nested pseudo-class lists recurse while parsing and matching.
        if self.depth >= 32 {
            return Err("selector nesting is too deep".into());
        }
        self.depth += 1;
        let mut out = vec![self.parse_selector()?];
        self.skip_ws();
        while self.peek() == Some(',') {
            self.bump();
            out.push(self.parse_selector()?);
            self.skip_ws();
        }
        self.depth -= 1;
        Ok(out)
    }

    fn parse_selector(&mut self) -> Result<Selector, SelectorError> {
        self.skip_ws();
        let first_join = self.parse_combinator();
        self.skip_ws();
        let first = self.parse_compound()?;
        let mut joins = vec![first_join.unwrap_or(Combinator::Descendant)];
        let mut parts = vec![first];
        loop {
            self.skip_ws();
            if self.at_end() || matches!(self.peek(), Some(',') | Some(')')) {
                break;
            }
            let join = if let Some(join) = self.parse_combinator() {
                join
            } else {
                return Err(format!("unexpected '{}'", self.peek().unwrap_or(' ')).into());
            };
            self.skip_ws();
            let next = self.parse_compound()?;
            joins.push(join);
            parts.push(next);
        }
        Ok(Selector { joins, parts })
    }

    fn parse_combinator(&mut self) -> Option<Combinator> {
        if self.peek() != Some('>') {
            return None;
        }
        self.bump();
        if self.peek() == Some('>') {
            self.bump();
            Some(Combinator::Descendant)
        } else {
            Some(Combinator::Child)
        }
    }

    fn take_word(&mut self) -> String {
        let start = self.pos;
        while self
            .peek()
            .is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '-'))
        {
            self.bump();
        }
        self.text[start..self.pos].to_owned()
    }

    fn take_name(&mut self, what: &str) -> Result<String, String> {
        let word = self.take_word();
        if word.is_empty() {
            return Err(format!("expected {what} name"));
        }
        Ok(word)
    }

    fn take_bracket(&mut self) -> (&str, bool) {
        let start = self.pos;
        let mut quote = None;
        let mut escaped = false;
        while let Some(c) = self.bump() {
            if escaped {
                escaped = false;
                continue;
            }
            if c == '\\' {
                escaped = true;
                continue;
            }
            if let Some(q) = quote {
                if c == q {
                    quote = None;
                }
            } else if c == '"' || c == '\'' {
                quote = Some(c);
            } else if c == ']' {
                let end = self.pos - 1;
                return (&self.text[start..end], true);
            }
        }
        (&self.text[start..], false)
    }

    fn parse_compound(&mut self) -> Result<Compound, SelectorError> {
        let mut c = Compound::default();
        let mut any = false;
        if let Some(ch) = self.peek()
            && !ch.is_whitespace()
            && !matches!(ch, '.' | '#' | '[' | ':' | '$' | '>' | ',' | ')')
        {
            c.class = Some(self.take_name("class")?);
            any = true;
        }
        loop {
            match self.peek() {
                Some('.') => {
                    self.bump();
                    c.tags.push(self.take_name("tag")?);
                    any = true;
                }
                Some('#') if c.name.is_none() => {
                    self.bump();
                    c.name = Some(self.take_name("instance")?);
                    any = true;
                }
                Some('[') => {
                    self.bump();
                    self.skip_ws();
                    if !self
                        .peek()
                        .is_some_and(|c| c == '$' || is_filter_name_char(c))
                    {
                        return Err(SelectorError::Measured(
                            "Expected identifier for a property name",
                        ));
                    }
                    let (content, closed) = self.take_bracket();
                    let content = content.to_owned();
                    c.filters.push(parse_filter(&content, closed)?);
                    any = true;
                }
                Some(':') => {
                    self.bump();
                    let name = self.take_name("pseudo-class")?;
                    if self.peek() != Some('(') {
                        return Err(format!("unknown pseudo-class :{name}").into());
                    }
                    self.bump();
                    let pseudo = match name.as_str() {
                        "not" => Pseudo::Not(self.parse_list()?),
                        "has" => Pseudo::Has(self.parse_list()?),
                        "in-radius" => {
                            self.skip_ws();
                            let start = self.pos;
                            while let Some(ch) = self.peek() {
                                if ch == ',' || ch == ')' || ch.is_whitespace() {
                                    break;
                                }
                                self.bump();
                            }
                            let token = self.text[start..self.pos].trim();
                            let radius: f64 = token
                                .parse()
                                .map_err(|_| "invalid in-radius distance".to_owned())?;
                            if !radius.is_finite() || radius < 0.0 {
                                return Err("invalid in-radius distance".into());
                            }
                            self.expect(',')?;
                            let selectors = self.parse_list()?;
                            Pseudo::InRadius { radius, selectors }
                        }
                        _ => return Err(format!("unknown pseudo-class :{name}").into()),
                    };
                    self.expect(')')?;
                    c.pseudos.push(pseudo);
                    any = true;
                }
                _ => break,
            }
        }
        if !any {
            return Err("expected selector".into());
        }
        Ok(c)
    }
}

fn is_filter_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '/')
}

fn parse_filter(content: &str, closed: bool) -> Result<Filter, SelectorError> {
    let text = content.trim();
    let (attribute, rest) = match text.strip_prefix('$') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let mut name_end = 0;
    for (i, c) in rest.char_indices() {
        if c.is_whitespace() || matches!(c, '=' | '<' | '>' | '!') {
            break;
        }
        if !is_filter_name_char(c) {
            return Err(format!("invalid filter name '{c}'").into());
        }
        name_end = i + c.len_utf8();
    }
    let name = &rest[..name_end];
    if name.is_empty() {
        return Err(if attribute {
            SelectorError::Measured("Expected identifier for an attribute name")
        } else {
            "expected attribute name".into()
        });
    }
    let rest = rest[name_end..].trim_start();
    if rest.is_empty() {
        if !closed && !attribute {
            return Err(SelectorError::Measured(
                "comparison operator expected after property name",
            ));
        }
        if !closed {
            return Err("unclosed '['".into());
        }
        if attribute {
            return Ok(Filter::AttributeExists(name.to_owned()));
        }
        return Err("property filter needs a value".into());
    }
    let (op, after) = if let Some(after) = rest.strip_prefix(">=") {
        (CompareOp::Ge, after)
    } else if let Some(after) = rest.strip_prefix("<=") {
        (CompareOp::Le, after)
    } else if let Some(after) = rest.strip_prefix('=') {
        if after.starts_with('=') || after.starts_with('!') {
            return Err("invalid comparison operator".into());
        }
        (CompareOp::Eq, after)
    } else if let Some(after) = rest.strip_prefix('>') {
        if after.starts_with('=') {
            return Err("invalid comparison operator".into());
        }
        (CompareOp::Gt, after)
    } else if let Some(after) = rest.strip_prefix('<') {
        if after.starts_with('=') {
            return Err("invalid comparison operator".into());
        }
        (CompareOp::Lt, after)
    } else {
        return Err(format!(
            "unexpected '{}' in filter",
            rest.chars().next().unwrap_or(' ')
        )
        .into());
    };
    if after.trim().is_empty() && !closed {
        return Err(SelectorError::Measured("Expected a property value"));
    }
    let value = parse_literal(after.trim())?;
    if !closed {
        return Err("unclosed '['".into());
    }
    Ok(if attribute {
        Filter::Attribute {
            name: name.to_owned(),
            op,
            value,
        }
    } else {
        Filter::Property {
            name: name.to_owned(),
            op,
            value,
        }
    })
}

fn parse_literal(text: &str) -> Result<Literal, String> {
    if text.is_empty() {
        return Err("expected filter value".into());
    }
    let first = text.chars().next().unwrap();
    if first == '"' || first == '\'' {
        let mut out = String::new();
        let mut escaped = false;
        let mut closed = false;
        let mut end = None;
        for (i, c) in text.char_indices().skip(1) {
            if escaped {
                out.push(match c {
                    'n' => '\n',
                    't' => '\t',
                    other => other,
                });
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == first {
                closed = true;
                end = Some(i + c.len_utf8());
                break;
            } else {
                out.push(c);
            }
        }
        if !closed || escaped {
            return Err("unclosed string".into());
        }
        if !text[end.unwrap_or(text.len())..].trim().is_empty() {
            return Err("unexpected text after string".into());
        }
        return Ok(Literal::String(out));
    }
    match text {
        "true" => return Ok(Literal::Bool(true)),
        "false" => return Ok(Literal::Bool(false)),
        _ => {}
    }
    if let Ok(n) = text.parse::<f64>()
        && n.is_finite()
    {
        return Ok(Literal::Number(n));
    }
    if text
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
    {
        return Ok(Literal::String(text.to_owned()));
    }
    Err(format!("invalid filter value '{text}'"))
}
