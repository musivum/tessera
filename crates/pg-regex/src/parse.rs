//! The parser of the forms a pattern may take. It reads PostgreSQL's
//! advanced syntax strictly: anything it is not sure of is refused, so
//! that its caller leaves the pattern to PostgreSQL, which answers it or
//! raises its own error. Reasons are met in reading order; the limit of
//! size, then the measure of a pattern that names a class, are checked
//! once the whole pattern is read.

use regex_syntax::hir::{ClassUnicode, ClassUnicodeRange};
use regex_syntax::utf8::Utf8Sequences;

use crate::error::{Refusal, RefusalKind};
use crate::{Class, Classes, Options};

/// The most characters a pattern may have.
pub(crate) const MAX_CHARS: usize = 1_000;
/// The most parentheses, of either kind, nested in one another.
pub(crate) const MAX_DEPTH: usize = 16;
/// The most groups that capture.
pub(crate) const MAX_GROUPS: u32 = 32;
/// The largest size of a pattern, its counts written out.
pub(crate) const MAX_SIZE: u64 = 10_000;
/// The largest number of a quantifier, PostgreSQL's `DUPMAX`.
pub(crate) const MAX_COUNT: u32 = 255;
/// The most ranges of characters the bracket expressions and the class
/// escapes of a pattern hold, all together, as the parser keeps them.
pub(crate) const MAX_RANGES: usize = 16_384;
/// The reason of a refusal past [`MAX_RANGES`].
const PAST_RANGES: &str = "ranges past 16 384";
/// The reason of a refusal for a member of a bracket expression.
const LEFT_OUT: &str = "a member the forms leave out";
/// The largest measure of a pattern that names a class, which
/// [`Regex::new`](crate::Regex::new) defines with its limits. The
/// automata of a class of Unicode's size grow, and take longer to build
/// or to refuse, with the copies of it the pattern writes out, so the
/// crate refuses such a pattern before it builds any automaton, so that
/// no compiling and no refusal passes some 90 ms, a tenth short of the
/// tenth of a second the limits keep. The weights and this limit were
/// set by the gate of the classes of Unicode, timed over the classes
/// PostgreSQL gives under three collations: of the weights it timed,
/// these refuse the fewest patterns built within 90 ms at a limit that
/// leaves none past it, as by its ranges a class of letters weighs too
/// little beside a negated class of middle size, and the size counts
/// `+` twice where the automaton holds it once; the least measure of a
/// case past 90 ms by them is 5 061, `[^[:upper:]]{1,7}` by ICU's
/// classes.
pub(crate) const MAX_MEASURE: u64 = 5_000;
/// The reason of a refusal past [`MAX_MEASURE`].
pub(crate) const PAST_MEASURE: &str = "a measure past 5 000";

/// A class PostgreSQL knows by name: the letter of its escape, if any,
/// the class given whose characters it holds, if any, and the characters
/// PostgreSQL fixes for it whatever the collation.
struct Named {
    name: &'static str,
    escape: Option<char>,
    given: Option<Class>,
    fixed: &'static [(char, char)],
}

/// The fourteen classes PostgreSQL knows by name (`classNames` of
/// `regc_locale.c`), with the characters its `cclasscvec` fixes for
/// `ascii`, `blank`, `cntrl` and `xdigit` and adds to `alnum` for `word`;
/// `\d`, `\s` and `\w` name `digit`, `space` and `word`.
static NAMES: [Named; 14] = [
    Named::of("alnum", None, Some(Class::Alnum), &[]),
    Named::of("alpha", None, Some(Class::Alpha), &[]),
    Named::of("ascii", None, None, &[('\0', '\x7f')]),
    Named::of("blank", None, None, &[('\t', '\t'), (' ', ' ')]),
    Named::of("cntrl", None, None, &[('\0', '\x1f'), ('\x7f', '\u{9f}')]),
    Named::of("digit", Some('d'), Some(Class::Digit), &[]),
    Named::of("graph", None, Some(Class::Graph), &[]),
    Named::of("lower", None, Some(Class::Lower), &[]),
    Named::of("print", None, Some(Class::Print), &[]),
    Named::of("punct", None, Some(Class::Punct), &[]),
    Named::of("space", Some('s'), Some(Class::Space), &[]),
    Named::of("upper", None, Some(Class::Upper), &[]),
    Named::of("xdigit", None, None, &[('0', '9'), ('A', 'F'), ('a', 'f')]),
    Named::of("word", Some('w'), Some(Class::Alnum), &[('_', '_')]),
];

impl Named {
    const fn of(
        name: &'static str,
        escape: Option<char>,
        given: Option<Class>,
        fixed: &'static [(char, char)],
    ) -> Named {
        Named {
            name,
            escape,
            given,
            fixed,
        }
    }
}

/// What a `\` and the character after it stand for.
enum Escape {
    /// A character.
    Char(char),
    /// A class, or its complement where the flag says so.
    Class(&'static Named, bool),
    /// A constraint: `\A` or `\Z`, the start or the end of the string, or
    /// a bound of a word, `\y`, `\Y`, `\m` or `\M`.
    Constraint(Constraint),
}

/// A constraint: a part that matches the empty piece at a place where it
/// holds, read on the whole string, whatever the place a search begins.
/// Without the flags `n`, `p` and `w`, which the crate does not take,
/// `^` is `\A` and `$` is `\Z`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Constraint {
    /// `^` or `\A`: the start of the string.
    Start,
    /// `$` or `\Z`: the end of the string.
    End,
    /// `\y`: a bound of a word, where a character of a word and one of
    /// none, or an end of the string, lie on its two sides.
    Bound,
    /// `\Y`: no bound of a word.
    NotBound,
    /// `\m` or `[[:<:]]`: the start of a word, none of its characters
    /// before and one after.
    WordStart,
    /// `\M` or `[[:>:]]`: the end of a word, one of its characters before
    /// and none after.
    WordEnd,
}

/// The class of the escape `\c`, and whether it is complemented: `\d`,
/// `\s` and `\w` name theirs, and `\D`, `\S` and `\W` its complement.
fn escaped(c: char) -> Option<(&'static Named, bool)> {
    let lower = c.to_ascii_lowercase();
    let named = NAMES.iter().find(|named| named.escape == Some(lower))?;
    Some((named, c != lower))
}

/// A part of a parsed pattern.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Node {
    /// One character, standing for itself.
    Char(char),
    /// `.`, any character.
    Any,
    /// A bracket expression: its members as ranges of characters, a
    /// single member a range of one.
    Class {
        ranges: Vec<(char, char)>,
        negated: bool,
    },
    /// Parts one after another, two or more.
    Concat(Vec<Node>),
    /// Branches of `|`, two or more, with no group that captures.
    Alt(Vec<Node>),
    /// A group; `capture` is its number from 1, or none for `(?:...)`.
    Group {
        capture: Option<u32>,
        node: Box<Node>,
    },
    /// A greedy quantifier: from `min` to `max` times, or more with no
    /// `max`. Its part has no group that captures.
    Repeat {
        node: Box<Node>,
        min: u32,
        max: Option<u32>,
    },
    /// A constraint, zero-width; never quantified alone.
    Constraint(Constraint),
}

impl Node {
    /// The bytes of memory the part holds beside itself.
    pub(crate) fn memory_usage(&self) -> usize {
        match self {
            Node::Char(_) | Node::Any | Node::Constraint(_) => 0,
            Node::Class { ranges, .. } => size_of_val(ranges.as_slice()),
            Node::Concat(nodes) | Node::Alt(nodes) => {
                size_of_val(nodes.as_slice()) + nodes.iter().map(Node::memory_usage).sum::<usize>()
            }
            Node::Group { node, .. } | Node::Repeat { node, .. } => {
                size_of::<Node>() + node.memory_usage()
            }
        }
    }

    /// Whether a group that captures lies in this part.
    pub(crate) fn captures(&self) -> bool {
        match self {
            Node::Char(_) | Node::Any | Node::Class { .. } | Node::Constraint(_) => false,
            Node::Concat(nodes) | Node::Alt(nodes) => nodes.iter().any(Node::captures),
            Node::Group { capture, node } => capture.is_some() || node.captures(),
            Node::Repeat { node, .. } => node.captures(),
        }
    }

    /// The size of the part, its counts written out, saturating.
    pub(crate) fn size(&self) -> u64 {
        match self {
            Node::Char(_) | Node::Any | Node::Class { .. } | Node::Constraint(_) => 1,
            Node::Concat(nodes) | Node::Alt(nodes) => nodes
                .iter()
                .fold(0, |sum, node| sum.saturating_add(node.size())),
            Node::Group { node, .. } => node.size(),
            Node::Repeat { node, min, max } => {
                let times = match max {
                    Some(max) => u64::from(*max),
                    None => u64::from(*min) + 1,
                };
                node.size().saturating_mul(times)
            }
        }
    }

    /// The measure of the part, saturating, as
    /// [`Regex::new`](crate::Regex::new) defines it with its limits.
    pub(crate) fn measure(&self) -> u64 {
        match self {
            Node::Char(_) | Node::Any | Node::Constraint(_) => 1,
            Node::Class { ranges, negated } => {
                let sequences = if *negated {
                    sequences(&complement(ranges))
                } else {
                    sequences(ranges)
                };
                sequences.max(1)
            }
            Node::Concat(nodes) | Node::Alt(nodes) => nodes
                .iter()
                .fold(0, |sum, node| sum.saturating_add(node.measure())),
            Node::Group { node, .. } => node.measure(),
            Node::Repeat { node, min, max } => {
                let times = max.map_or(u64::from(*min).max(1), u64::from);
                node.measure().saturating_mul(times)
            }
        }
    }
}

/// The sequences of UTF-8 bytes the characters of `ranges` compile to.
pub(crate) fn sequences(ranges: &[(char, char)]) -> u64 {
    ranges
        .iter()
        .map(|&(first, last)| Utf8Sequences::new(first, last).count() as u64)
        .sum()
}

/// A parsed pattern.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Parsed {
    /// The pattern without the constraints its flags stand for.
    pub(crate) node: Node,
    /// Whether a `^` or `\A` first ties the match to the string's start.
    pub(crate) start: bool,
    /// Whether a `$` or `\Z` last ties the match to the string's end.
    pub(crate) end: bool,
    /// The groups that capture.
    pub(crate) groups: u32,
    /// Whether a bound of a word reads an `alnum` that holds characters
    /// past ASCII, or that is given over ASCII alone, which the automata
    /// cannot read: a string with a byte past ASCII is given up where its
    /// search would walk it.
    pub(crate) past_ascii: bool,
}

/// The alternation being read at one level of parentheses.
#[derive(Clone, Copy, Default)]
struct Level {
    /// The byte of the level's `(`; 0 for the whole pattern.
    open: usize,
    /// A `|` was met in it.
    bar: bool,
    /// A group that captures was met in it, at any depth.
    capture: bool,
}

struct Parser<'a> {
    /// The pattern's characters with the byte where each starts.
    chars: Vec<(usize, char)>,
    /// The bytes of the pattern.
    len: usize,
    /// The next character to read.
    at: usize,
    /// The groups that capture met so far.
    groups: u32,
    /// The levels of parentheses open, the whole pattern's first; it is
    /// never popped.
    levels: Vec<Level>,
    /// Whether a `(` not followed by `?:` is a group that captures; else
    /// it is read as `(?:`.
    capturing: bool,
    /// The cases a pattern read without regard to case is folded by.
    cases: Option<crate::Cases<'a>>,
    /// The classes given, which the classes of the pattern read.
    classes: Classes<'a>,
    /// The ranges the bracket expressions and the class escapes read so
    /// far hold.
    ranges: usize,
    /// Whether a class was named, by an escape or a name.
    named: bool,
    /// Whether a bound of a word read an `alnum` past ASCII, or given over
    /// ASCII alone.
    past_ascii: bool,
}

fn form(place: usize, reason: &'static str) -> Refusal {
    Refusal::new(RefusalKind::Form, place, reason)
}

fn limit(place: usize, reason: &'static str) -> Refusal {
    Refusal::new(RefusalKind::Limit, place, reason)
}

/// The refusal for a character that the cases given lack.
fn missing_cases(place: usize) -> Refusal {
    Refusal::new(
        RefusalKind::MissingCases,
        place,
        "a character whose cases the rows lack",
    )
}

fn missing_class(class: Class, place: usize, reason: &'static str) -> Refusal {
    Refusal::new(RefusalKind::MissingClass(class), place, reason)
}

/// Parses `pattern`, or refuses it with the first reason met.
pub(crate) fn parse(pattern: &str) -> Result<Parsed, Refusal> {
    parse_with(pattern, Options::new())
}

/// Parses `pattern` with every `(` read as `(?:`, as PostgreSQL compiles
/// a pattern whose caller asks for no group, or refuses it with the first
/// reason met.
pub(crate) fn parse_without_groups(pattern: &str) -> Result<Parsed, Refusal> {
    parse_with(pattern, Options::new().without_groups(true))
}

/// Parses `pattern` read as `options` say: without its groups as
/// [`parse_without_groups`] reads it, without regard to case folded by
/// the cases they give, as PostgreSQL's `allcases` and `range` fold a
/// pattern compiled with `REG_ICASE`, and its classes by the characters
/// they give. Refuses it with the first reason met, the measure of a
/// pattern that names a class last.
pub(crate) fn parse_with(pattern: &str, options: Options<'_>) -> Result<Parsed, Refusal> {
    let (parsed, named) = parse_unmeasured(pattern, options)?;
    if named && parsed.node.measure() > MAX_MEASURE {
        return Err(limit(0, PAST_MEASURE));
    }
    Ok(parsed)
}

/// Parses `pattern` as [`parse_with`] does but for the measure, and
/// tells whether it names a class, which the measure needs.
pub(crate) fn parse_unmeasured(
    pattern: &str,
    options: Options<'_>,
) -> Result<(Parsed, bool), Refusal> {
    if pattern.is_empty() {
        return Err(form(0, "the empty pattern"));
    }
    let mut parser = Parser {
        // One past the limit is enough to refuse there, and keeps the
        // parser's memory within the limit whatever the pattern's length.
        chars: pattern.char_indices().take(MAX_CHARS + 1).collect(),
        len: pattern.len(),
        at: 0,
        groups: 0,
        levels: vec![Level::default()],
        capturing: !options.without_groups,
        cases: options.cases,
        classes: options.classes,
        ranges: 0,
        named: false,
        past_ascii: false,
    };
    let node = parser.alternation()?;
    if parser.peek()?.is_some() {
        // Only a `)` stops the whole pattern's alternation early.
        return Err(form(parser.place(), "a ) without its ("));
    }
    let (node, start, end) = flags(node);
    if node.size() > MAX_SIZE {
        return Err(limit(0, "a size past 10 000"));
    }
    let parsed = Parsed {
        node,
        start,
        end,
        groups: parser.groups,
        past_ascii: parser.past_ascii,
    };
    Ok((parsed, parser.named))
}

/// The flags of a parsed pattern and what is left of it: `start` where
/// the first part of a concatenation on top is the start of the string
/// and the parts after it are not empty, then `end` where the last part
/// is the end of the string and the parts before it are not empty, each
/// taken out. So a pattern of the anchors' two places of old, `^` or `\A`
/// first and `$` or `\Z` last, with no `|` outside a group, around a
/// pattern that is not empty, keeps its flags and its parsed pattern, and
/// `^$` is `start` and a node `$`.
fn flags(node: Node) -> (Node, bool, bool) {
    let Node::Concat(mut parts) = node else {
        return (node, false, false);
    };
    // A concatenation holds two parts at least, so one is left after the
    // first.
    let start = parts.first() == Some(&Node::Constraint(Constraint::Start));
    if start {
        parts.remove(0);
    }
    let end = parts.len() > 1 && parts.last() == Some(&Node::Constraint(Constraint::End));
    if end {
        parts.pop();
    }
    let node = match <[Node; 1]>::try_from(parts) {
        Ok([only]) => only,
        Err(mut parts) => {
            // Kept for the pattern's life: no room past its parts.
            parts.shrink_to_fit();
            Node::Concat(parts)
        }
    };
    (node, start, end)
}

impl Parser<'_> {
    /// The byte where the next character starts, or the pattern's end.
    fn place(&self) -> usize {
        self.chars
            .get(self.at)
            .map_or(self.len, |&(place, _)| place)
    }

    /// The next character, if any; reading past the limit of characters
    /// is refused there.
    fn peek(&self) -> Result<Option<char>, Refusal> {
        if self.at >= MAX_CHARS && self.at < self.chars.len() {
            return Err(limit(self.place(), "more than 1 000 characters"));
        }
        Ok(self.chars.get(self.at).map(|&(_, c)| c))
    }

    /// The character after the next one, looked at to decide what the
    /// next one is; it is read, and its limit checked, in its turn.
    fn peek2(&self) -> Option<char> {
        self.chars.get(self.at + 1).map(|&(_, c)| c)
    }

    /// The next character, read.
    fn bump(&mut self) -> Result<Option<char>, Refusal> {
        let c = self.peek()?;
        if c.is_some() {
            self.at += 1;
        }
        Ok(c)
    }

    /// Whether the innermost level met a group that captures.
    fn level_captures(&self) -> bool {
        self.levels.last().is_some_and(|level| level.capture)
    }

    /// Branches of `|` up to a `)` or the end.
    fn alternation(&mut self) -> Result<Node, Refusal> {
        let mut branches = Vec::new();
        loop {
            branches.push(self.branch()?);
            if self.peek()? != Some('|') {
                let node = match branches.pop() {
                    Some(only) if branches.is_empty() => only,
                    Some(last) => {
                        branches.push(last);
                        // Kept for the pattern's life: no room past its
                        // branches, which its memory counts.
                        branches.shrink_to_fit();
                        Node::Alt(branches)
                    }
                    None => return Err(form(self.place(), "an empty branch")),
                };
                return Ok(node);
            }
            let place = self.place();
            if self.level_captures() {
                return Err(form(place, "a | over a group that captures"));
            }
            if let Some(level) = self.levels.last_mut() {
                level.bar = true;
            }
            self.at += 1;
        }
    }

    /// Parts up to a `|`, a `)` or the end.
    fn branch(&mut self) -> Result<Node, Refusal> {
        let mut parts = Vec::new();
        while !matches!(self.peek()?, None | Some('|' | ')')) {
            parts.push(self.piece()?);
        }
        let node = match parts.pop() {
            Some(only) if parts.is_empty() => only,
            Some(last) => {
                parts.push(last);
                parts.shrink_to_fit();
                Node::Concat(parts)
            }
            None => return Err(self.empty_branch()?),
        };
        Ok(node)
    }

    /// The refusal of an empty branch, by what ends it.
    fn empty_branch(&self) -> Result<Refusal, Refusal> {
        let place = self.place();
        let top = self.levels.len() == 1;
        Ok(match self.peek()? {
            Some(')') if top => form(place, "a ) without its ("),
            None if !top => {
                let open = self.levels.last().map_or(0, |level| level.open);
                form(open, "a group not closed")
            }
            _ => form(place, "an empty branch"),
        })
    }

    /// An atom and its quantifier, if any.
    fn piece(&mut self) -> Result<Node, Refusal> {
        let atom = self.atom()?;
        let place = self.place();
        // Refused at the quantifier's first character, before its bound
        // is read.
        if atom.captures() && matches!(self.peek()?, Some('?' | '*' | '+' | '{')) {
            return Err(form(place, "a quantified group that captures"));
        }
        // PostgreSQL's error, "quantifier operand invalid"; a group that
        // holds a constraint may be quantified.
        if matches!(atom, Node::Constraint(_))
            && matches!(self.peek()?, Some('?' | '*' | '+' | '{'))
        {
            return Err(form(place, "a quantifier after a constraint"));
        }
        let Some((min, max)) = self.quantifier()? else {
            return Ok(atom);
        };
        if let Some('?' | '*' | '+' | '{') = self.peek()? {
            return Err(form(self.place(), "a quantifier after a quantifier"));
        }
        Ok(Node::Repeat {
            node: Box::new(atom),
            min,
            max,
        })
    }

    /// A quantifier, if one comes next: its least and its largest count.
    fn quantifier(&mut self) -> Result<Option<(u32, Option<u32>)>, Refusal> {
        let place = self.place();
        let counts = match self.peek()? {
            Some('?') => (0, Some(1)),
            Some('*') => (0, None),
            Some('+') => (1, None),
            Some('{') => {
                self.at += 1;
                return self.bound(place).map(Some);
            }
            _ => return Ok(None),
        };
        self.at += 1;
        Ok(Some(counts))
    }

    /// A bound after its `{`: `{m}`, `{m,}` or `{m,n}`.
    fn bound(&mut self, place: usize) -> Result<(u32, Option<u32>), Refusal> {
        let refused = || form(place, "a bound the forms leave out");
        let min = self.number().ok_or_else(refused)??;
        match self.bump()? {
            Some('}') => Ok((min, Some(min))),
            Some(',') if self.peek()? == Some('}') => {
                self.at += 1;
                Ok((min, None))
            }
            Some(',') => {
                let max = self.number().ok_or_else(refused)??;
                if self.bump()? != Some('}') || max < min {
                    return Err(refused());
                }
                Ok((min, Some(max)))
            }
            _ => Err(refused()),
        }
    }

    /// A count of a bound: decimal digits without a leading zero but for
    /// 0 itself, at most 255; none when the digits are not such a count.
    fn number(&mut self) -> Option<Result<u32, Refusal>> {
        let mut value: u32 = 0;
        let mut digits = 0;
        loop {
            let c = match self.peek() {
                Ok(Some(c @ '0'..='9')) => c,
                Ok(_) => break,
                Err(refusal) => return Some(Err(refusal)),
            };
            if digits == 1 && value == 0 {
                return None;
            }
            value = value * 10 + (u32::from(c) - u32::from('0'));
            digits += 1;
            if value > MAX_COUNT {
                return None;
            }
            self.at += 1;
        }
        (digits > 0).then_some(Ok(value))
    }

    /// One atom: a character, an escape, `.`, a bracket expression, a
    /// group or a constraint, `[[:<:]]` and `[[:>:]]` only as a whole
    /// bracket expression, as PostgreSQL's lexer reads them.
    fn atom(&mut self) -> Result<Node, Refusal> {
        let place = self.place();
        let Some(c) = self.bump()? else {
            return Err(form(place, "an empty branch"));
        };
        match c {
            '\\' => match self.escape(place)? {
                Escape::Char(c) => self.plain(place, c),
                Escape::Constraint(constraint) => self.constraint(place, constraint),
                Escape::Class(named, complemented) => {
                    let mut ranges = Vec::new();
                    self.class(place, named, complemented, &mut ranges)?;
                    self.kept(place, ranges, complemented)
                }
            },
            '.' => Ok(Node::Any),
            '[' if self.follows("[:<:]]".chars())? => self.constraint(place, Constraint::WordStart),
            '[' if self.follows("[:>:]]".chars())? => self.constraint(place, Constraint::WordEnd),
            '[' => self.bracket(place),
            '(' => self.group(place),
            '^' => Ok(Node::Constraint(Constraint::Start)),
            '$' => Ok(Node::Constraint(Constraint::End)),
            '*' | '+' | '?' | '{' => Err(form(place, "a quantifier with nothing before it")),
            ']' | '}' => Err(form(place, "a character the forms leave out")),
            c => self.plain(place, c),
        }
    }

    /// The lower and the upper case of `c`, met at `place`, by which a
    /// pattern read without regard to case folds it; none with regard to
    /// case, and a refusal where the cases lack `c`.
    fn cases_of(&self, place: usize, c: char) -> Result<Option<(char, char)>, Refusal> {
        self.cases
            .map(|cases| cases.of(c).ok_or_else(|| missing_cases(place)))
            .transpose()
    }

    /// A character that stands for itself, met at `place`; without regard
    /// to case, as PostgreSQL's `allcases` folds it, the class of its lower
    /// and its upper case, which leaves the character out where it is
    /// neither, and the character alone where it is both.
    fn plain(&self, place: usize, c: char) -> Result<Node, Refusal> {
        Ok(match self.cases_of(place, c)? {
            None => Node::Char(c),
            Some((lower, upper)) if lower == upper => Node::Char(lower),
            Some((lower, upper)) => Node::Class {
                ranges: vec![(lower, lower), (upper, upper)],
                negated: false,
            },
        })
    }

    /// The constraint `constraint` met at `place`: a bound of a word only
    /// where its characters of ASCII are the letters and the digits
    /// ([`words_of_ascii`](Parser::words_of_ascii)).
    fn constraint(&mut self, place: usize, constraint: Constraint) -> Result<Node, Refusal> {
        if !matches!(constraint, Constraint::Start | Constraint::End) {
            self.words_of_ascii(place)?;
        }
        Ok(Node::Constraint(constraint))
    }

    /// Refuses a bound of a word met at `place` unless the class `alnum`
    /// given holds among the characters of ASCII the letters and the
    /// digits and no other. PostgreSQL's characters of a word are `alnum`
    /// and `_`, and the automata's bytes of a word ASCII's letters, digits
    /// and `_`, every byte past ASCII none, so the two agree on every
    /// string of ASCII; where `alnum` holds characters past ASCII too, or
    /// is given over ASCII alone, so that it may hold some, the pattern
    /// gives up a string with a byte past ASCII where its search would walk
    /// it. The characters of ASCII are compared as characters, not as the
    /// ranges given, so `0-4` and `5-9` are the digits.
    fn words_of_ascii(&mut self, place: usize) -> Result<(), Refusal> {
        let alnum = self.classes.of(Class::Alnum).ok_or_else(|| {
            let reason = "a bound of a word whose characters are not given";
            missing_class(Class::Alnum, place, reason)
        })?;
        // The ranges ascend apart, so their characters of ASCII ascend.
        let ascii = alnum
            .iter()
            .flat_map(|&(first, last)| first..=last.min('\x7f'));
        if !ascii.eq(('\0'..='\x7f').filter(char::is_ascii_alphanumeric)) {
            return Err(form(
                place,
                "a bound of a word whose characters of ASCII are not the letters and digits",
            ));
        }
        self.past_ascii |= self.classes.over_ascii(Class::Alnum)
            || alnum.last().is_some_and(|&(_, last)| !last.is_ascii());
        Ok(())
    }

    /// The character, the class or the constraint after a `\`, read as
    /// PostgreSQL's `lexescape` reads it; a refusal is at `place`.
    fn escape(&mut self, place: usize) -> Result<Escape, Refusal> {
        let c = match self.bump()? {
            Some('A') => return Ok(Escape::Constraint(Constraint::Start)),
            Some('Z') => return Ok(Escape::Constraint(Constraint::End)),
            Some('y') => return Ok(Escape::Constraint(Constraint::Bound)),
            Some('Y') => return Ok(Escape::Constraint(Constraint::NotBound)),
            Some('m') => return Ok(Escape::Constraint(Constraint::WordStart)),
            Some('M') => return Ok(Escape::Constraint(Constraint::WordEnd)),
            Some('a') => '\x07',
            // A backspace and a backslash, not the bounds of a word that
            // other engines read.
            Some('b') => '\x08',
            Some('B') => '\\',
            Some('e') => '\x1b',
            Some('f') => '\x0c',
            Some('n') => '\n',
            Some('r') => '\r',
            Some('t') => '\t',
            Some('v') => '\x0b',
            Some('x') => self.code(place, 16, 1, 255)?,
            Some('u') => self.code(place, 16, 4, 4)?,
            Some('U') => self.code(place, 16, 8, 8)?,
            // The `0` and two digits at most: PostgreSQL reads three.
            Some('0') => self.code(place, 8, 0, 2)?,
            Some(c) if !c.is_ascii_alphanumeric() => c,
            Some(c) => {
                let (named, complemented) =
                    escaped(c).ok_or_else(|| form(place, "an escape the forms leave out"))?;
                return Ok(Escape::Class(named, complemented));
            }
            None => return Err(form(place, "a \\ at the end")),
        };
        Ok(Escape::Char(c))
    }

    /// The character whose code the digits that come next write in base
    /// `radix`: every digit up to the first other character or `most` of
    /// them, as PostgreSQL's `lexdigits` reads them. Refused at `place`
    /// where they are fewer than `least`, PostgreSQL's error, or their
    /// code is no scalar value of Unicode, which no string of UTF-8 holds;
    /// PostgreSQL keeps the low 32 bits of a longer code.
    fn code(
        &mut self,
        place: usize,
        radix: u32,
        least: usize,
        most: usize,
    ) -> Result<char, Refusal> {
        let mut code: u32 = 0;
        let mut digits = 0;
        while digits < most
            && let Some(digit) = self.peek()?.and_then(|c| c.to_digit(radix))
        {
            self.at += 1;
            digits += 1;
            code = code.saturating_mul(radix).saturating_add(digit);
        }
        if digits < least {
            return Err(form(place, "a code of too few digits"));
        }
        char::from_u32(code).ok_or_else(|| form(place, "a code of no character"))
    }

    /// Adds to `ranges` the characters of the class `named`, met at
    /// `place`: those PostgreSQL fixes for it, and those of the class given
    /// that it reads, as they are, not folded, as PostgreSQL's
    /// `cclasscvec` builds a class; without regard to case `upper` and
    /// `lower` read `alpha`. Refused where that class is not given, and,
    /// before any range is read, where its ranges, with one more where it
    /// is `complemented`, pass [`MAX_RANGES`] alone.
    fn class(
        &mut self,
        place: usize,
        named: &Named,
        complemented: bool,
        ranges: &mut Vec<(char, char)>,
    ) -> Result<(), Refusal> {
        self.named = true;
        let given = match named.given {
            None => &[][..],
            Some(Class::Upper | Class::Lower) if self.cases.is_some() => {
                self.given(place, Class::Alpha)?
            }
            Some(class) => self.given(place, class)?,
        };
        if named.fixed.len() + given.len() + usize::from(complemented) > MAX_RANGES {
            return Err(limit(place, PAST_RANGES));
        }
        ranges.extend_from_slice(named.fixed);
        ranges.extend_from_slice(given);
        Ok(())
    }

    /// The ranges of `class`, read at `place` by a form that reads it past
    /// ASCII too, or the refusal of a class not given, or given over ASCII
    /// alone, which the bounds of a word alone read.
    fn given(&self, place: usize, class: Class) -> Result<&[(char, char)], Refusal> {
        if self.classes.over_ascii(class) {
            let reason = "a class given over ASCII alone read past it";
            return Err(missing_class(class, place, reason));
        }
        self.classes
            .of(class)
            .ok_or_else(|| missing_class(class, place, "a class whose characters are not given"))
    }

    /// What the character `c` just read inside a bracket expression
    /// begins there, read whole: an escape after a `\`, a class after
    /// `[:`, or the character itself, a `[` too. A refusal is at `place`;
    /// refused are a collating element and an equivalence class, after
    /// `[.` and `[=`, and a name PostgreSQL does not know.
    fn element(&mut self, place: usize, c: char) -> Result<Escape, Refusal> {
        match c {
            '\\' => self.escape(place),
            '[' if matches!(self.peek()?, Some('.' | '=' | ':')) => {
                let named = self.named_class()?;
                let named = named.ok_or_else(|| form(place, LEFT_OUT))?;
                Ok(Escape::Class(named, false))
            }
            c => Ok(Escape::Char(c)),
        }
    }

    /// The class `[:name:]` whose `[` was just read inside a bracket
    /// expression, its other characters read; none where no name
    /// PostgreSQL knows follows, which the forms leave out there. A name
    /// ends at the first `:]`, as PostgreSQL's lexer reads it, and no name
    /// it knows holds one.
    fn named_class(&mut self) -> Result<Option<&'static Named>, Refusal> {
        for named in &NAMES {
            if self.follows(":".chars().chain(named.name.chars()).chain(":]".chars()))? {
                return Ok(Some(named));
            }
        }
        Ok(None)
    }

    /// Whether the characters `wanted` come next, read through the cursor,
    /// so that a character past the limit of characters is refused where
    /// it is: the cursor past them where they do, and where it was where
    /// they do not.
    fn follows(&mut self, wanted: impl Iterator<Item = char>) -> Result<bool, Refusal> {
        let start = self.at;
        for c in wanted {
            if self.bump()? != Some(c) {
                self.at = start;
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The part of a bracket expression or a class escape met at `place`,
    /// of `ranges` sorted and joined; refused where the ranges of the
    /// pattern's bracket expressions and class escapes pass their limit.
    fn kept(
        &mut self,
        place: usize,
        mut ranges: Vec<(char, char)>,
        negated: bool,
    ) -> Result<Node, Refusal> {
        join(&mut ranges);
        self.ranges += ranges.len();
        if self.ranges > MAX_RANGES {
            return Err(limit(place, PAST_RANGES));
        }
        // Kept for the pattern's life: no room past its ranges.
        ranges.shrink_to_fit();
        Ok(Node::Class { ranges, negated })
    }

    /// A bracket expression, after its `[`, read in one pass as
    /// PostgreSQL's lexer reads it: a `-` is a member when it is first,
    /// first after `^`, or before the closing `]`, and between two members
    /// it makes a range, whose end it may be itself, as in `[+--]`; an
    /// escape of one character is that character and nothing more, so
    /// `\]` closes nothing and `\-` makes no range. Whether a member is
    /// first is told by its place, whatever the members before it added,
    /// as a class given with no character adds none. Without regard to
    /// case, as PostgreSQL's `brackpart` reads it, a single member is the
    /// lower and the upper case of its character, as `allcases` folds it,
    /// and a range keeps its characters and gains the cases of each, as
    /// `range` folds it ([`fold`](Parser::fold)); a class adds its
    /// characters, not folded, and a complemented one, `\D`, `\S` or `\W`,
    /// every character outside its class, as PostgreSQL adds it after the
    /// other members; `negated` complements the members so read.
    fn bracket(&mut self, place: usize) -> Result<Node, Refusal> {
        let negated = self.peek()? == Some('^');
        if negated {
            self.at += 1;
        }
        let opened = self.at;
        let mut ranges = Vec::new();
        loop {
            let at = self.place();
            let first = self.at == opened;
            let member = match self.bump()? {
                None => return Err(form(place, "a bracket expression not closed")),
                Some(']') if !first => break,
                Some('-') if !first && self.peek()? != Some(']') => {
                    return Err(form(at, "a - the forms leave out"));
                }
                Some(c) => self.element(at, c)?,
            };
            let lo = match member {
                Escape::Char(c) => c,
                Escape::Class(named, complemented) => {
                    self.member(at, named, complemented, &mut ranges)?;
                    continue;
                }
                Escape::Constraint(_) => return Err(form(at, LEFT_OUT)),
            };
            if self.peek()? == Some('-') && self.peek2() != Some(']') {
                self.at += 1;
                // Every refusal of a range is at its first end.
                let hi = match self.bump()? {
                    None => return Err(form(place, "a bracket expression not closed")),
                    Some(c) => self.element(at, c)?,
                };
                match hi {
                    Escape::Char(hi) if lo <= hi => {
                        ranges.push((lo, hi));
                        self.fold(at, lo, hi, &mut ranges)?;
                        // The cases of many ranges, most of them the same.
                        if self.cases.is_some() && ranges.len() > MAX_RANGES {
                            self.joined(place, &mut ranges)?;
                            debug_assert!(ranges.len() <= MAX_RANGES);
                        }
                    }
                    _ => return Err(form(at, "a range the forms leave out")),
                }
            } else {
                match self.cases_of(at, lo)? {
                    None => ranges.push((lo, lo)),
                    Some((lower, upper)) => ranges.extend([(lower, lower), (upper, upper)]),
                }
            }
        }
        self.kept(place, ranges, negated)
    }

    /// Adds to `ranges`, the members of a bracket expression, the lower
    /// and the upper case of each character of the range `lo-hi`, met at
    /// `place`, that lie outside it, as PostgreSQL's `range` adds them;
    /// none with regard to case, and a refusal where the cases lack a
    /// character of the range.
    fn fold(
        &self,
        place: usize,
        lo: char,
        hi: char,
        ranges: &mut Vec<(char, char)>,
    ) -> Result<(), Refusal> {
        let Some(cases) = self.cases else {
            return Ok(());
        };
        let rows = cases.range(lo, hi).ok_or_else(|| missing_cases(place))?;
        ranges.extend(
            rows.iter()
                .flat_map(|&(_, lower, upper)| [lower, upper])
                .filter(|c| !(lo..=hi).contains(c))
                .map(|c| (c, c)),
        );
        Ok(())
    }

    /// Adds to `ranges`, the members of a bracket expression, the class
    /// `named` met at `place`, or every character outside it where
    /// `complemented`; then joins them ([`joined`](Parser::joined)). So
    /// while a bracket expression is read they hold at most about twice
    /// the limit, the members before, within it but for a few hundred with
    /// regard to case, and the class; or, without regard to case, the
    /// members within it and the cases of one range, two for each row the
    /// caller gave ([`bracket`](Parser::bracket) joins them past it).
    fn member(
        &mut self,
        place: usize,
        named: &Named,
        complemented: bool,
        ranges: &mut Vec<(char, char)>,
    ) -> Result<(), Refusal> {
        if complemented {
            let mut class = Vec::new();
            self.class(place, named, true, &mut class)?;
            join(&mut class);
            ranges.extend(complement(&class));
        } else {
            self.class(place, named, false, ranges)?;
        }
        self.joined(place, ranges)
    }

    /// Joins `ranges`, the members of a bracket expression read so far, and
    /// refuses them at `place` where they pass [`MAX_RANGES`] with the
    /// ranges of the pattern before them.
    fn joined(&self, place: usize, ranges: &mut Vec<(char, char)>) -> Result<(), Refusal> {
        join(ranges);
        if self.ranges + ranges.len() > MAX_RANGES {
            return Err(limit(place, PAST_RANGES));
        }
        Ok(())
    }

    /// A group, after its `(`.
    fn group(&mut self, place: usize) -> Result<Node, Refusal> {
        // The whole pattern's level is not a parenthesis.
        if self.levels.len() > MAX_DEPTH {
            return Err(limit(place, "parentheses more than 16 deep"));
        }
        let capture = if self.peek()? == Some('?') {
            self.at += 1;
            if self.bump()? != Some(':') {
                return Err(form(place, "a group the forms leave out"));
            }
            None
        } else if !self.capturing {
            None
        } else {
            if self.groups == MAX_GROUPS {
                return Err(limit(place, "more than 32 groups that capture"));
            }
            if self.levels.iter().any(|level| level.bar) {
                return Err(form(place, "a group that captures under a |"));
            }
            self.groups += 1;
            for level in &mut self.levels {
                level.capture = true;
            }
            Some(self.groups)
        };
        self.levels.push(Level {
            open: place,
            ..Level::default()
        });
        let node = self.alternation()?;
        self.levels.pop();
        if self.bump()? != Some(')') {
            return Err(form(place, "a group not closed"));
        }
        Ok(Node::Group {
            capture,
            node: Box::new(node),
        })
    }
}

/// Sorts `ranges` and joins those that overlap or touch, as the automata
/// read them: a folded range repeats the cases inside it, and a class may
/// hold characters of other members. U+D7FF touches U+E000, as no character
/// lies between them: were they apart, the complement that `regex-syntax`
/// makes would hold both. The sort is stable, so that ranges already sorted
/// in runs, as the members before a class and the class, are merged in a
/// pass.
pub(crate) fn join(ranges: &mut Vec<(char, char)>) {
    ranges.sort();
    ranges.dedup_by(|next, last| {
        let joined = u32::from(next.0) <= u32::from(last.1) + 1
            || (last.1, next.0) == ('\u{D7FF}', '\u{E000}');
        if joined {
            last.1 = last.1.max(next.1);
        }
        joined
    });
}

/// The characters that none of `ranges`, joined ([`join`]), holds, as
/// ranges ascending and apart, every scalar value of Unicode but those.
fn complement(ranges: &[(char, char)]) -> Vec<(char, char)> {
    let mut class = ClassUnicode::new(
        ranges
            .iter()
            .map(|&(first, last)| ClassUnicodeRange::new(first, last)),
    );
    class.negate();
    class
        .ranges()
        .iter()
        .map(|range| (range.start(), range.end()))
        .collect()
}
