//! CSS, read token by token and written again from the tokens it knows.
//!
//! Only what is unambiguous is read: a declaration with an escape, an unknown function or a property
//! that does not draw is dropped. Nothing that was not understood is written, so a browser that
//! recovers from errors in another way finds none to recover from.

use crate::Error;
use crate::references::Steps;
use crate::vocabulary::{self, Reach};

/// A `url(#id)` in a value: what it reaches, and the id.
pub(crate) struct Reference {
    pub reach: Reach,
    pub id: String,
}

/// A rule whose elements refer to others.
pub(crate) struct Rule {
    pub selectors: String,
    pub references: Vec<Reference>,
}

/// Adds the rules of `css` that stay to `out`. Those that refer to other elements are returned too.
pub(crate) fn stylesheet(css: &str, out: &mut String) -> Vec<Rule> {
    let mut references = Vec::new();
    rules(&mut Lexer(css), false, out, &mut references);
    references
}

/// Adds the declarations of `css` that stay to `out`.
pub(crate) fn declarations(css: &str, out: &mut String) -> Vec<Reference> {
    let mut references = Vec::new();
    block(&mut Lexer(css), true, out, &mut references);
    references
}

/// Adds `css`, the value of an attribute, to `out` if it stays.
pub(crate) fn value(css: &str, reach: Reach, out: &mut String) -> Option<Vec<Reference>> {
    let mut references = Vec::new();
    let mut lexer = Lexer(css);
    let valid = read_value(&mut lexer, Some(reach), out, &mut references) && lexer.0.is_empty();
    valid.then_some(references)
}

/// The part of `url(…)` after its `#`, if it is one this drawing can answer.
///
/// An id a browser would have to decode, or that holds what means something in CSS, is refused.
pub(crate) fn fragment(url: &str) -> Option<&str> {
    let id = url.strip_prefix('#')?;
    let plain = |c: char| {
        !c.is_whitespace()
            && !c.is_control()
            && !matches!(c, '*' | ';' | '{' | '}' | '%' | '\\' | '"' | '\'' | '(' | ')' | '<' | '>' | '&' | '#')
    };
    (!id.is_empty() && id.chars().all(plain)).then_some(id)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Token<'a> {
    /// White space or comments.
    Space,
    Ident(&'a str),
    /// `name(`, by its name.
    Function(&'a str),
    /// `@name`.
    At(&'a str),
    /// `#name`.
    Hash(&'a str),
    /// With its quotes.
    String(&'a str),
    /// With its unit.
    Number(&'a str),
    /// `url(…)`, by its address without quotes.
    Url(&'a str),
    Delim(char),
    /// What is not read any further, such as an escape.
    Unknown,
}

/// The tokens of the CSS that is left.
#[derive(Clone, Copy)]
struct Lexer<'a>(&'a str);

impl<'a> Lexer<'a> {
    fn peek(&self) -> Option<Token<'a>> {
        { *self }.next()
    }

    /// Skips white space and comments.
    fn skip_space(&mut self) {
        while self.peek() == Some(Token::Space) {
            self.next();
        }
    }

    /// Cuts `length` bytes off.
    fn take(&mut self, length: usize) -> &'a str {
        let (taken, rest) = self.0.split_at(length);
        self.0 = rest;
        taken
    }

    fn take_while(&mut self, matches: impl Fn(char) -> bool) -> &'a str {
        self.take(self.0.find(|c| !matches(c)).unwrap_or(self.0.len()))
    }

    /// The length of a comment or of HTML's comment marks, which CSS skips, if one is next.
    fn comment(&self) -> Option<usize> {
        if let Some(comment) = self.0.strip_prefix("/*") {
            return Some(comment.find("*/").map_or(self.0.len(), |end| end + 4));
        }
        ["<!--", "-->"].iter().find(|mark| self.0.starts_with(**mark)).map(|mark| mark.len())
    }

    /// Whether a name is next.
    fn is_name(&self) -> bool {
        let rest = self.0.strip_prefix('-').unwrap_or(self.0);
        rest.starts_with(|c: char| {
            c.is_ascii_alphabetic() || c == '_' || !c.is_ascii() || (c == '-' && rest.len() < self.0.len())
        })
    }

    fn is_number(&self) -> bool {
        let rest = self.0.strip_prefix(['+', '-']).unwrap_or(self.0);
        rest.strip_prefix('.').unwrap_or(rest).starts_with(|c: char| c.is_ascii_digit())
    }

    fn name(&mut self) -> &'a str {
        self.take_while(is_name_char)
    }

    /// The rest of a number after its first character, which may be a sign, digit or point.
    fn number(&mut self) -> Token<'a> {
        let start = self.0;
        self.take(1);
        self.take_while(|c| c.is_ascii_digit());
        if self.0.starts_with('.') && self.0[1..].starts_with(|c: char| c.is_ascii_digit()) {
            self.take(1);
            self.take_while(|c| c.is_ascii_digit());
        }
        let exponent = self.0.strip_prefix(['e', 'E']).map(|rest| rest.strip_prefix(['+', '-']).unwrap_or(rest));
        if let Some(exponent) = exponent.filter(|rest| rest.starts_with(|c: char| c.is_ascii_digit())) {
            self.0 = exponent;
            self.take_while(|c| c.is_ascii_digit());
        }
        if self.0.starts_with('%') {
            self.take(1);
        } else if self.is_name() {
            self.name();
        }
        Token::Number(&start[..start.len() - self.0.len()])
    }

    /// The string whose opening quote is next.
    ///
    /// One that would be CSS without its quotes is not read, for whoever finds other quotes than we.
    fn string(&mut self) -> Token<'a> {
        let quote = self.0.as_bytes()[0];
        let end =
            self.0.bytes().skip(1).position(|byte| byte == quote || matches!(byte, b'\\' | b'\n' | b'\r' | b'\x0C'));
        match end.map(|end| end + 1) {
            Some(end) if self.0.as_bytes()[end] == quote => {
                let string = self.take(end + 1);
                let css = string.contains(['(', ')', '{', '}', '@', ';']) || string.contains("/*");
                if css { Token::Unknown } else { Token::String(string) }
            }
            _ => {
                self.take(1);
                Token::Unknown
            }
        }
    }

    /// What follows `url(`.
    fn url(&mut self) -> Token<'a> {
        self.take_while(is_space);
        let url = if self.0.starts_with(['"', '\'']) {
            match self.string() {
                Token::String(string) => &string[1..string.len() - 1],
                _ => return Token::Unknown,
            }
        } else {
            self.take_while(|c| !is_space(c) && !matches!(c, ')' | '(' | '"' | '\'' | '\\'))
        };
        self.take_while(is_space);
        if !self.0.starts_with(')') {
            return Token::Unknown;
        }
        self.take(1);
        Token::Url(url)
    }
}

impl<'a> Iterator for Lexer<'a> {
    type Item = Token<'a>;

    fn next(&mut self) -> Option<Token<'a>> {
        let first = self.0.chars().next()?;
        if is_space(first) || self.comment().is_some() {
            while let Some(length) = self.comment().or_else(|| self.0.starts_with(is_space).then_some(1)) {
                self.take(length);
            }
            return Some(Token::Space);
        }
        if self.is_number() {
            return Some(self.number());
        }
        if self.is_name() {
            let name = self.name();
            if !self.0.starts_with('(') {
                return Some(Token::Ident(name));
            }
            self.take(1);
            return Some(if name.eq_ignore_ascii_case("url") { self.url() } else { Token::Function(name) });
        }
        if matches!(first, '"' | '\'') {
            return Some(self.string());
        }
        self.take(first.len_utf8());
        Some(match first {
            '#' if self.0.starts_with(is_name_char) => Token::Hash(self.name()),
            '@' if self.is_name() => Token::At(self.name()),
            '\\' => Token::Unknown,
            _ => Token::Delim(first),
        })
    }
}

fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0C')
}

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_') || !c.is_ascii()
}

/// Reads rules to the end, or to that of the block they are in.
fn rules(lexer: &mut Lexer<'_>, nested: bool, out: &mut String, references: &mut Vec<Rule>) {
    loop {
        lexer.skip_space();
        let start = out.len();
        let read = match lexer.peek() {
            None => return,
            Some(Token::Delim('}')) => {
                lexer.next();
                if nested {
                    return;
                }
                continue;
            }
            Some(Token::At(name)) => {
                lexer.next();
                match name.to_ascii_lowercase().as_str() {
                    "media" if !nested => media(lexer, out, references),
                    name @ ("keyframes" | "-webkit-keyframes") => keyframes(name, lexer, out),
                    _ => false,
                }
            }
            Some(_) => rule(lexer, out, references),
        };
        if !read {
            out.truncate(start);
            skip_rule(lexer);
        }
    }
}

/// `selectors{declarations}`. Whether it could be read up to its block.
fn rule(lexer: &mut Lexer<'_>, out: &mut String, rules: &mut Vec<Rule>) -> bool {
    let start = out.len();
    if !prelude(lexer, is_selector, out) {
        return false;
    }
    let selectors = out[start..out.len() - 1].to_owned();
    let body = out.len();
    let mut references = Vec::new();
    block(lexer, false, out, &mut references);
    if out.len() == body {
        out.truncate(start);
        return true;
    }
    out.push('}');
    if !references.is_empty() {
        rules.push(Rule { selectors, references });
    }
    true
}

/// `@media condition{rules}`.
fn media(lexer: &mut Lexer<'_>, out: &mut String, references: &mut Vec<Rule>) -> bool {
    out.push_str("@media ");
    let condition = |token: Token<'_>| {
        matches!(token, Token::Ident(_) | Token::Number(_) | Token::Delim('(' | ')' | ':' | ',' | '/'))
    };
    if !prelude(lexer, condition, out) {
        return false;
    }
    rules(lexer, true, out, references);
    out.push('}');
    true
}

/// `@keyframes name{selector{declarations}}`.
fn keyframes(rule: &str, lexer: &mut Lexer<'_>, out: &mut String) -> bool {
    out.push('@');
    out.push_str(rule);
    out.push(' ');
    if !prelude(lexer, |token| matches!(token, Token::Ident(_) | Token::String(_)), out) {
        return false;
    }
    loop {
        lexer.skip_space();
        match lexer.peek() {
            None => break,
            Some(Token::Delim('}')) => {
                lexer.next();
                break;
            }
            Some(_) => {}
        }
        let start = out.len();
        if !prelude(lexer, |token| matches!(token, Token::Ident(_) | Token::Number(_) | Token::Delim(',')), out) {
            out.truncate(start);
            skip_rule(lexer);
            continue;
        }
        let mut references = Vec::new();
        block(lexer, false, out, &mut references);
        // Which elements it is about is not known here.
        if references.is_empty() { out.push('}') } else { out.truncate(start) }
    }
    out.push('}');
    true
}

fn is_selector(token: Token<'_>) -> bool {
    match token {
        Token::Ident(_) | Token::Hash(_) | Token::Number(_) | Token::String(_) => true,
        Token::Function(name) => vocabulary::is_pseudo_class(&name.to_ascii_lowercase()),
        Token::Delim(delim) => ".*>+-~,:)[]=^$|".contains(delim),
        _ => false,
    }
}

/// Adds what is before a block and its `{` to `out`, if there is something and `allowed` accepts it.
fn prelude(lexer: &mut Lexer<'_>, allowed: impl Fn(Token<'_>) -> bool, out: &mut String) -> bool {
    let start = out.len();
    let mut depth = 0_usize;
    lexer.skip_space();
    loop {
        // Not taken, so that skipping the rule finds its end.
        match lexer.peek() {
            Some(Token::Delim('{')) if depth == 0 => {
                lexer.next();
                out.truncate(out.trim_end().len());
                out.push('{');
                return out.len() > start + 1;
            }
            Some(Token::Space) => out.push(' '),
            Some(token) if allowed(token) => {
                match token {
                    Token::Function(_) | Token::Delim('(' | '[') => depth += 1,
                    Token::Delim(')' | ']') if depth == 0 => return false,
                    Token::Delim(')' | ']') => depth -= 1,
                    _ => {}
                }
                write(token, out);
            }
            _ => return false,
        }
        lexer.next();
    }
}

/// Skips to the end of a rule: a `;`, or that of its block.
fn skip_rule(lexer: &mut Lexer<'_>) {
    let mut depth = 0_usize;
    while let Some(token) = lexer.peek() {
        match token {
            // The end of the block around the rule.
            Token::Delim('}') if depth == 0 => return,
            Token::Delim('{') => depth += 1,
            Token::Delim('}') => depth -= 1,
            _ => {}
        }
        lexer.next();
        if depth == 0 && matches!(token, Token::Delim(';' | '}')) {
            return;
        }
    }
}

/// Adds the declarations that stay, up to the end or, unless it is `alone`, that of the block.
fn block(lexer: &mut Lexer<'_>, alone: bool, out: &mut String, references: &mut Vec<Reference>) {
    let first = out.len();
    loop {
        lexer.skip_space();
        match lexer.peek() {
            None => return,
            Some(Token::Delim('}')) if !alone => {
                lexer.next();
                return;
            }
            Some(Token::Delim(';')) => {
                lexer.next();
                continue;
            }
            Some(_) => {}
        }
        let (start, known) = (out.len(), references.len());
        if start > first {
            out.push(';');
        }
        if !declaration(lexer, out, references) {
            out.truncate(start);
            references.truncate(known);
            skip_declaration(lexer, alone);
        }
    }
}

/// `property:value`, up to what ends it.
fn declaration(lexer: &mut Lexer<'_>, out: &mut String, references: &mut Vec<Reference>) -> bool {
    // A token that does not belong is not taken, so that skipping the declaration finds its end.
    let Some(Token::Ident(name)) = lexer.peek() else { return false };
    lexer.next();
    lexer.skip_space();
    if lexer.peek() != Some(Token::Delim(':')) {
        return false;
    }
    lexer.next();
    let reach = if name.starts_with("--") {
        // What a variable refers to depends on where it is used, so it may not refer to anything.
        out.push_str(name);
        None
    } else {
        let name = name.to_ascii_lowercase();
        let Some(reach) = vocabulary::property(name.strip_prefix("-webkit-").unwrap_or(&name)) else { return false };
        out.push_str(&name);
        Some(reach)
    };
    out.push(':');
    read_value(lexer, reach, out, references) && matches!(lexer.peek(), None | Some(Token::Delim(';' | '}')))
}

fn skip_declaration(lexer: &mut Lexer<'_>, alone: bool) {
    let mut depth = 0_usize;
    while let Some(token) = lexer.peek() {
        match token {
            Token::Delim(';') if depth == 0 => return,
            Token::Delim('}') if depth == 0 && !alone => return,
            Token::Delim('{') => depth += 1,
            Token::Delim('}') => depth = depth.saturating_sub(1),
            _ => {}
        }
        lexer.next();
    }
}

/// Adds a value up to its end or the first token that cannot be in it. Whether there is one, with
/// every function closed. Without a `reach` it may not refer to anything.
fn read_value(lexer: &mut Lexer<'_>, reach: Option<Reach>, out: &mut String, references: &mut Vec<Reference>) -> bool {
    let mut depth = 0_usize;
    let mut space = false;
    lexer.skip_space();
    let start = out.len();
    while let Some(token) = lexer.peek() {
        match token {
            Token::Space => {
                space = true;
                lexer.next();
                continue;
            }
            Token::Ident(_)
            | Token::Hash(_)
            | Token::Number(_)
            | Token::String(_)
            | Token::Delim(',' | '/' | '!' | '+' | '-' | '*') => {}
            Token::Function(name) if vocabulary::is_function(&name.to_ascii_lowercase()) => depth += 1,
            Token::Delim('(') => depth += 1,
            Token::Delim(')') if depth > 0 => depth -= 1,
            Token::Url(url) => {
                let (Some(id), Some(reach)) = (fragment(url), reach) else { return false };
                references.push(Reference { reach, id: id.to_owned() });
            }
            _ => break,
        }
        if space && out.len() > start {
            out.push(' ');
        }
        space = false;
        write(token, out);
        lexer.next();
    }
    depth == 0 && out.len() > start
}

fn write(token: Token<'_>, out: &mut String) {
    let (before, text, after) = match token {
        Token::Space => ("", " ", ""),
        Token::Ident(text) | Token::Number(text) | Token::String(text) => ("", text, ""),
        Token::Function(name) => ("", name, "("),
        Token::At(name) => ("@", name, ""),
        Token::Hash(name) => ("#", name, ""),
        Token::Url(url) => ("url(", url, ")"),
        Token::Delim(delim) => return out.push(delim),
        Token::Unknown => ("", "", ""),
    };
    out.push_str(before);
    out.push_str(text);
    out.push_str(after);
}

/// An element as a selector sees it.
pub(crate) trait Subject: Sized {
    fn name(&self) -> &str;
    fn id(&self) -> &str;
    /// Its `class`.
    fn classes(&self) -> &str;
    fn parent(&self) -> Option<Self>;
}

/// What a selector asks of one element: `name#id.class`.
#[derive(Default)]
struct Compound<'a> {
    name: Option<&'a str>,
    id: Option<&'a str>,
    classes: Vec<&'a str>,
}

impl Compound<'_> {
    fn matches(&self, subject: &impl Subject, steps: &mut Steps) -> Result<bool, Error> {
        steps.take(1 + subject.classes().len() * self.classes.len() / 8)?;
        // A page in quirks mode ignores the case.
        let has =
            |class: &&str| subject.classes().split_ascii_whitespace().any(|known| known.eq_ignore_ascii_case(class));
        Ok(self.name.is_none_or(|name| name.eq_ignore_ascii_case(subject.name()))
            && self.id.is_none_or(|id| id.eq_ignore_ascii_case(subject.id()))
            && self.classes.iter().all(has))
    }
}

/// A list of selectors that matches every element the ones it was read from do, and some more: it
/// knows no attributes or pseudo-classes, takes a child for any descendant, and knows no siblings.
pub(crate) struct Selectors<'a>(Vec<Vec<Compound<'a>>>);

impl<'a> Selectors<'a> {
    /// Reads selectors [`stylesheet`] has written.
    pub(crate) fn new(selectors: &'a str) -> Self {
        let mut read = vec![vec![Compound::default()]];
        let mut lexer = Lexer(selectors);
        let mut apart = false;
        while let Some(token) = lexer.next() {
            if matches!(token, Token::Space | Token::Delim('>')) {
                apart = true;
                continue;
            }
            let list = read.last_mut().expect("starts with one selector");
            if std::mem::take(&mut apart) && !matches!(token, Token::Delim(',' | '+' | '~')) {
                list.push(Compound::default());
            }
            let compound = list.last_mut().expect("starts with one compound");
            match token {
                // What is before it is about a sibling, and before that about any element.
                Token::Delim('+' | '~') => *list = vec![Compound::default()],
                Token::Delim(',') => read.push(vec![Compound::default()]),
                Token::Ident(name) => compound.name = Some(name),
                Token::Hash(id) => compound.id = Some(id),
                Token::Delim('.') => {
                    if let Some(Token::Ident(class)) = lexer.next() {
                        compound.classes.push(class);
                    }
                }
                Token::Delim(':') => pseudo(&mut lexer),
                Token::Delim('[') => {
                    lexer.find(|token| *token == Token::Delim(']'));
                }
                _ => {}
            }
        }
        Self(read)
    }

    pub(crate) fn matches(&self, subject: impl Subject, steps: &mut Steps) -> Result<bool, Error> {
        for compounds in &self.0 {
            if matches_all(compounds, &subject, steps)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// Whether `subject` matches the last of `compounds`, and elements around it the others in order.
fn matches_all(compounds: &[Compound<'_>], subject: &impl Subject, steps: &mut Steps) -> Result<bool, Error> {
    let Some((last, around)) = compounds.split_last() else { return Ok(false) };
    if !last.matches(subject, steps)? {
        return Ok(false);
    }
    let mut left = around;
    let mut above = subject.parent();
    while let (Some((compound, rest)), Some(ancestor)) = (left.split_last(), above) {
        if compound.matches(&ancestor, steps)? {
            left = rest;
        }
        above = ancestor.parent();
    }
    Ok(left.is_empty())
}

/// Skips what follows the `:` of a pseudo-class, or of a pseudo-element after one more.
fn pseudo(lexer: &mut Lexer<'_>) {
    if lexer.peek() == Some(Token::Delim(':')) {
        lexer.next();
    }
    let mut depth = usize::from(matches!(lexer.next(), Some(Token::Function(_))));
    while depth > 0 {
        match lexer.next() {
            Some(Token::Function(_)) => depth += 1,
            Some(Token::Delim(')')) => depth -= 1,
            Some(_) => {}
            None => return,
        }
    }
}
