//! The layout document: what formatting code produces and the printer consumes.
//!
//! The primitives are those of docs/ai/formatting/engine.md (after Wadler and Prettier):
//! `text`, `line`, `softline`, `hardline`, `group`, `indent`, `align`, `if_break`, `fill`,
//! `conditional_group`, `line_suffix` and `break_parent`.
//!
//! concept: layout-document
//! what: The Wadler-style layout document that formatting code builds and the printer consumes.
//! tools: Prettier doc builders
//! reads: grammar:language

use std::borrow::Cow;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Clone, Debug, PartialEq)]
pub enum Doc {
    Nil,
    /// Literal text. It may contain newlines (verbatim code); the printer then restarts the
    /// column count after the last one and does not re-indent the following lines.
    Text(Cow<'static, str>),
    /// Text of one line whose trailing blanks are significant (block scalar content): the
    /// printer does not trim them at the next line break.
    Verbatim(String),
    /// Text that starts a line at column 0 whatever the indentation (a preprocessor directive, or
    /// disabled code): the printer takes back the indentation of a blank line, or first starts a
    /// new line if the current one has content. It breaks the enclosing groups.
    LineStart(String),
    /// Contents that start their own line indented this many levels (or columns) less than the
    /// current indentation (all of it with `Levels(usize::MAX)`): the printer takes back the
    /// indentation of a blank line, or first starts a new line. It breaks the enclosing groups.
    Outdent(Outdent, Box<Doc>),
    /// A hard line break, unless the current line is empty. Starts an own-line comment that
    /// follows text on the line the formatter chose. It breaks the enclosing groups.
    NewlineIfNeeded,
    /// A space when the enclosing group fits on one line, else a newline.
    Line,
    /// Nothing when the enclosing group fits on one line, else a newline.
    SoftLine,
    /// Always a newline; forces every enclosing group to break.
    HardLine,
    Concat(Vec<Doc>),
    Group(Box<Group>),
    Indent(Box<Doc>),
    /// Indent by this many extra spaces (not levels); [`ALIGN_TO_COLUMN`]: up to the column the
    /// contents start at.
    Align(usize, Box<Doc>),
    /// `broken` when the enclosing group (or, with `group`, the group with that id, printed
    /// before it) is broken, else `flat`.
    IfBreak {
        broken: Box<Doc>,
        flat: Box<Doc>,
        group: Option<GroupId>,
    },
    /// Alternating `content, separator, content, ...`; separators break only where the next
    /// content no longer fits.
    Fill(Vec<Doc>),
    /// Printed at the end of the current line (trailing comments).
    LineSuffix(Box<Doc>),
    /// Forces every enclosing group to break.
    BreakParent,
    /// Contents indented one level when the group with this id was printed broken (the group
    /// decides the indentation of a later part of the line).
    IndentIfBreak(GroupId, Box<Doc>),
    /// A line comment (`// text`) printed at the current column: when it is wider than the limit
    /// (the second field), it wraps at a blank onto lines that start with `//`.
    Reflow(Box<(String, usize)>),
    /// Takes this many columns when a group is measured and prints nothing: the width of a line
    /// comment that [`Doc::LineSuffix`] puts at the end of the line.
    Reserve(usize),
    /// The first document when a line of the probe's width fits `levels` indentation levels below
    /// the current one, together with what follows it on its line, else the second.
    FitsBelow(Box<FitsBelow>),
    /// A subtree that is cloned by reference count: layouts that try several candidates share
    /// the documents the candidates have in common instead of copying them (see [`shared`]).
    Shared(Arc<SharedDoc>),
    /// Prints as its contents; a parent's layout code reads the tag with [`Doc::label_of`].
    Label(&'static str, Box<Doc>),
    /// Prints as its contents; printed flat, the contents must be at most this many columns wide
    /// on one line, or the group around it does not fit (rustfmt's `fn_call_width`).
    Cap(usize, Box<Doc>),
    /// Prints as its contents, unless a line of them is wider than the limit of the printer
    /// (not counting a trailing `//` comment, nor a line of a fallback inside): then it prints
    /// the text (rustfmt leaves a statement it cannot fit as the source has it).
    Fallback(Arc<str>, Box<Doc>),
    /// A hard line when a line suffix is pending, else nothing: what follows must not move before
    /// the comment (it does not break the enclosing groups).
    LineSuffixBoundary,
    /// When a line suffix is pending, the comments of the suffixes go on lines of their own at
    /// this indentation, each after a hard line, and the line suffix is gone (a line comment of
    /// the header that the line ends in is the first line of the body that opens here).
    SuffixInside,
}

/// How far [`Doc::Outdent`] moves a line out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outdent {
    /// Indentation levels.
    Levels(usize),
    /// Columns, not rounded to levels; never past column 0.
    Columns(usize),
    /// The column of the comment that ended the line before (a comment under it continues it);
    /// the given one (where the comment stood in the source) when no comment did.
    Suffix(usize),
}

/// The parts of [`Doc::FitsBelow`].
#[derive(Clone, Debug, PartialEq)]
pub struct FitsBelow {
    pub levels: usize,
    /// A [`Doc::Reserve`] of the width of the line.
    pub probe: Doc,
    pub fits: Doc,
    pub otherwise: Doc,
    /// `otherwise` is a layout on the line of what came before, `fits` the same below it; the
    /// printer lays out both and picks like rustfmt (`prefer_below`).
    pub prefer: bool,
}

impl FitsBelow {
    /// The layout that measures and flattens: `fits` (or, of a preference, `otherwise`).
    fn same_line(&self) -> &Doc {
        if self.prefer {
            &self.otherwise
        } else {
            &self.fits
        }
    }
}

/// Names a group so that [`Doc::IndentIfBreak`] can ask whether it was printed broken.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GroupId(u32);

/// The id that [`at_line_start`] reads: the printer answers it by where the cursor is.
pub const LINE_START: GroupId = GroupId(u32::MAX);

/// `yes` when the document starts a line (the cursor is at the indentation), else `no`.
pub fn at_line_start(yes: Doc, no: Doc) -> Doc {
    Doc::IfBreak {
        broken: Box::new(yes),
        flat: Box::new(no),
        group: Some(LINE_START),
    }
}

/// [`at_line_start`] for a document that starts at most `columns` columns after the
/// indentation of its line (`+ a.b`): `yes` then, else `no`.
pub fn near_line_start(columns: usize, yes: Doc, no: Doc) -> Doc {
    Doc::IfBreak {
        broken: Box::new(yes),
        flat: Box::new(no),
        group: Some(GroupId(u32::MAX - columns.min(15) as u32)),
    }
}

/// The columns after the line's indentation that a group id of [`near_line_start`] allows.
pub fn near_line_start_columns(id: GroupId) -> Option<usize> {
    (id.0 > u32::MAX - 16 && id != LINE_START).then(|| (u32::MAX - id.0) as usize)
}

/// The whitespace of a [`fill`] in front of an item that another follows: the pair needs one
/// column more than the line has.
pub fn fill_gap(ws: Doc) -> Doc {
    Doc::Label(FILL_GAP, Box::new(ws))
}

/// [`fill_gap`] asking `columns` more than the line has.
pub fn fill_gap_by(ws: Doc, columns: usize) -> Doc {
    (0..columns).fold(ws, |d, _| fill_gap(d))
}

pub(crate) const FILL_GAP: &str = "fill-gap";

pub(crate) const FITS_STOP: &str = "fits-stop";

/// A point that ends what a measure of the document in front of it sees: what follows does not
/// count against that document's width (a head laid out without its body).
pub fn fits_stop() -> Doc {
    label(FITS_STOP, nil())
}

pub fn new_group_id() -> GroupId {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    GroupId(NEXT.fetch_add(1, Ordering::Relaxed))
}

/// The contents of [`Doc::Shared`], with whether they force a break (decided once, when shared).
#[derive(Debug, PartialEq)]
pub struct SharedDoc {
    pub doc: Doc,
    pub forced: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub contents: Doc,
    /// Alternative layouts of a conditional group, tried in order after `contents` (which is
    /// the first candidate). Empty for an ordinary group.
    pub states: Vec<Doc>,
    pub broken: bool,
    pub id: Option<GroupId>,
}

impl Doc {
    pub fn is_nil(&self) -> bool {
        matches!(self, Doc::Nil)
    }

    /// The tag of a [`label`], also through [`shared`].
    pub fn label_of(&self) -> Option<&'static str> {
        match self {
            Doc::Label(l, _) => Some(l),
            Doc::Shared(s) => s.doc.label_of(),
            _ => None,
        }
    }

    /// Does printing this document contain a forced line break (a hard line, a broken group)?
    pub fn will_break(&self) -> bool {
        match self {
            Doc::HardLine | Doc::BreakParent | Doc::LineStart(_) | Doc::NewlineIfNeeded => true,
            Doc::Outdent(..) => true,
            Doc::Shared(s) => s.forced,
            Doc::Concat(parts) | Doc::Fill(parts) => parts.iter().any(Doc::will_break),
            Doc::Group(g) => g.broken || g.contents.will_break(),
            Doc::Indent(x)
            | Doc::Align(_, x)
            | Doc::Label(_, x)
            | Doc::Fallback(_, x)
            | Doc::IndentIfBreak(_, x)
            | Doc::LineSuffix(x) => x.will_break(),
            Doc::IfBreak { broken, flat, .. } => broken.will_break() || flat.will_break(),
            _ => false,
        }
    }

    /// Can printing this document break a line anywhere (a line, a soft line or a hard line)?
    pub fn has_break_point(&self) -> bool {
        match self {
            Doc::Line | Doc::SoftLine | Doc::HardLine | Doc::BreakParent => true,
            Doc::LineStart(_) | Doc::NewlineIfNeeded | Doc::Outdent(..) => true,
            Doc::Text(s) => s.contains('\n'),
            Doc::Concat(ps) | Doc::Fill(ps) => ps.iter().any(Doc::has_break_point),
            Doc::Group(g) => {
                g.contents.has_break_point() || g.states.iter().any(Doc::has_break_point)
            }
            Doc::Indent(d)
            | Doc::Align(_, d)
            | Doc::Label(_, d)
            | Doc::Fallback(_, d)
            | Doc::Cap(_, d)
            | Doc::IndentIfBreak(_, d)
            | Doc::LineSuffix(d) => d.has_break_point(),
            Doc::IfBreak { broken, flat, .. } => broken.has_break_point() || flat.has_break_point(),
            Doc::Shared(s) => s.doc.has_break_point(),
            _ => false,
        }
    }

    /// The width of the document printed on one line, `None` when it has a forced line break.
    pub fn flat_width(&self) -> Option<usize> {
        Some(match self {
            Doc::Nil
            | Doc::SoftLine
            | Doc::LineSuffix(_)
            | Doc::LineSuffixBoundary
            | Doc::SuffixInside => 0,
            Doc::Text(s) => {
                if s.contains('\n') {
                    return None;
                }
                cols(s)
            }
            Doc::Verbatim(s) => {
                if s.contains('\n') {
                    return None;
                }
                cols(s)
            }
            Doc::Reserve(n) => *n,
            Doc::Line => 1,
            Doc::Concat(ps) | Doc::Fill(ps) => {
                let mut n = 0;
                for p in ps {
                    n += p.flat_width()?;
                }
                n
            }
            Doc::Group(g) => {
                if g.broken {
                    return None;
                }
                g.contents.flat_width()?
            }
            Doc::Cap(n, d) => {
                let w = d.flat_width()?;
                if w > *n {
                    return None;
                }
                w
            }
            Doc::Indent(d)
            | Doc::Align(_, d)
            | Doc::Label(_, d)
            | Doc::Fallback(_, d)
            | Doc::IndentIfBreak(_, d) => d.flat_width()?,
            Doc::IfBreak { flat, .. } => flat.flat_width()?,
            Doc::Shared(s) => s.doc.flat_width()?,
            Doc::FitsBelow(f) => f.same_line().flat_width()?,
            _ => return None,
        })
    }

    /// The document with the group at the end of its spine (the arguments of a call that ends a
    /// path, the body of a closure) kept out of its flat layout: a conditional group loses its
    /// first candidate, an ordinary group is broken. A hugged last argument that is wider than its
    /// share of the line breaks its own list this way.
    pub fn broken_tail(self) -> Doc {
        match self {
            Doc::Concat(mut ps) => {
                let at = ps
                    .iter()
                    .rposition(|p| !matches!(p, Doc::Text(_) | Doc::Nil));
                if let Some(i) = at {
                    let p = std::mem::replace(&mut ps[i], Doc::Nil);
                    ps[i] = p.broken_tail();
                }
                Doc::Concat(ps)
            }
            Doc::Label(t, d) => Doc::Label(t, Box::new(d.broken_tail())),
            Doc::Fallback(t, d) => Doc::Fallback(t, Box::new(d.broken_tail())),
            Doc::Indent(d) => Doc::Indent(Box::new(d.broken_tail())),
            Doc::Shared(s) => s.doc.clone().broken_tail(),
            Doc::Group(mut g) => {
                if g.states.len() > 1 {
                    g.states.remove(0);
                    g.contents = g.states[0].clone().broken_tail();
                    g.states[0] = g.contents.clone();
                } else if g.broken {
                    g.contents = g.contents.broken_tail();
                } else {
                    g.broken = true;
                }
                Doc::Group(g)
            }
            other => other,
        }
    }

    /// The number of lines the group at the end of the spine takes when it breaks at each of its
    /// own lines (the arguments of a call that ends a path: one per line), the line it starts on
    /// included; 1 when the spine ends in no group.
    pub fn tail_lines(&self) -> usize {
        fn own(d: &Doc) -> usize {
            match d {
                Doc::Line | Doc::SoftLine => 1,
                Doc::Concat(ps) => ps.iter().map(own).sum(),
                Doc::Indent(d) | Doc::Align(_, d) | Doc::Label(_, d) | Doc::Cap(_, d) => own(d),
                _ => 0,
            }
        }
        match self {
            Doc::Concat(ps) => ps
                .iter()
                .rposition(|p| !matches!(p, Doc::Text(_) | Doc::Nil))
                .map_or(1, |i| ps[i].tail_lines()),
            Doc::Label(_, d) | Doc::Fallback(_, d) | Doc::Indent(d) => d.tail_lines(),
            Doc::Shared(s) => s.doc.tail_lines(),
            Doc::Group(g) => 1 + own(&g.contents),
            _ => 1,
        }
    }

    /// The width of the document up to its first possible line break.
    pub fn head_width(&self) -> usize {
        self.head(false)
    }

    /// [`head_width`](Self::head_width) where a conditional group is read in its second layout
    /// (the last argument hugging the opening bracket).
    pub fn hugged_head_width(&self) -> usize {
        self.head(true)
    }

    fn head(&self, hug: bool) -> usize {
        fn walk(d: &Doc, w: &mut usize, hug: bool) -> bool {
            match d {
                Doc::Text(s) => match s.split_once('\n') {
                    Some((line, _)) => {
                        *w += cols(line);
                        true
                    }
                    None => {
                        *w += cols(s);
                        false
                    }
                },
                Doc::Verbatim(s) => {
                    *w += cols(s);
                    false
                }
                Doc::Line | Doc::SoftLine | Doc::HardLine => true,
                Doc::Concat(ps) => ps.iter().any(|p| walk(p, w, hug)),
                Doc::Group(g) => match g.states.get(1) {
                    Some(second) if hug => walk(second, w, hug),
                    _ => walk(&g.contents, w, hug),
                },
                Doc::Indent(d)
                | Doc::Align(_, d)
                | Doc::Label(_, d)
                | Doc::Fallback(_, d)
                | Doc::Cap(_, d)
                | Doc::IndentIfBreak(_, d) => walk(d, w, hug),
                Doc::IfBreak { flat, .. } => walk(flat, w, hug),
                Doc::Shared(s) => walk(&s.doc, w, hug),
                _ => false,
            }
        }
        let mut w = 0;
        walk(self, &mut w, hug);
        w
    }

    /// Does the document end in a forced line break? Looks at the last part only.
    pub fn ends_in_hardline(&self) -> bool {
        match self {
            Doc::HardLine => true,
            Doc::Concat(ps) => ps.last().is_some_and(Doc::ends_in_hardline),
            Doc::Indent(d) | Doc::Align(_, d) | Doc::Label(_, d) | Doc::Fallback(_, d) => {
                d.ends_in_hardline()
            }
            _ => false,
        }
    }

    /// The width of the document printed on one line up to its first forced line break (the whole
    /// document when it has none).
    pub fn width_to_hardline(&self) -> usize {
        fn walk(d: &Doc, w: &mut usize) -> bool {
            match d {
                Doc::Text(s) => *w += cols(s),
                Doc::Verbatim(s) => *w += cols(s),
                Doc::Reserve(n) => *w += n,
                Doc::Line => *w += 1,
                Doc::HardLine | Doc::LineStart(_) => return true,
                Doc::Concat(ps) | Doc::Fill(ps) => return ps.iter().any(|p| walk(p, w)),
                Doc::Group(g) => return walk(&g.contents, w),
                Doc::Label(SHORT_BODY, _) => {
                    *w += 1;
                    return true;
                }
                Doc::Indent(d)
                | Doc::Align(_, d)
                | Doc::Label(_, d)
                | Doc::Fallback(_, d)
                | Doc::Cap(_, d)
                | Doc::IndentIfBreak(_, d) => {
                    return walk(d, w);
                }
                Doc::IfBreak { flat, .. } => return walk(flat, w),
                Doc::Shared(s) => return walk(&s.doc, w),
                _ => {}
            }
            false
        }
        let mut w = 0;
        walk(self, &mut w);
        w
    }

    /// The document with the first short body (a [`SHORT_BODY`] label) before its first forced
    /// line break printed over several lines, or `None` when there is none.
    pub fn expanded_short_body(&self) -> Option<Doc> {
        fn walk(d: &Doc, done: &mut bool) -> Option<Doc> {
            Some(match d {
                Doc::HardLine | Doc::LineStart(_) => {
                    *done = true;
                    return None;
                }
                Doc::Label(SHORT_BODY, inner) => {
                    *done = true;
                    let Doc::Group(g) = &**inner else { return None };
                    let g = Group {
                        broken: true,
                        ..(**g).clone()
                    };
                    Doc::Label(SHORT_BODY, Box::new(Doc::Group(Box::new(g))))
                }
                Doc::Concat(ps) => {
                    for (i, p) in ps.iter().enumerate() {
                        if let Some(r) = walk(p, done) {
                            let mut out = ps.clone();
                            out[i] = r;
                            return Some(Doc::Concat(out));
                        }
                        if *done {
                            return None;
                        }
                    }
                    return None;
                }
                Doc::Group(g) => Doc::Group(Box::new(Group {
                    contents: walk(&g.contents, done)?,
                    ..(**g).clone()
                })),
                Doc::Indent(x) => Doc::Indent(Box::new(walk(x, done)?)),
                Doc::Align(n, x) => Doc::Align(*n, Box::new(walk(x, done)?)),
                Doc::Label(l, x) => Doc::Label(l, Box::new(walk(x, done)?)),
                Doc::Fallback(t, x) => Doc::Fallback(t.clone(), Box::new(walk(x, done)?)),
                Doc::Shared(s) => walk(&s.doc, done)?,
                Doc::FitsBelow(f) => {
                    *done = true;
                    f.otherwise.clone()
                }
                _ => return None,
            })
        }
        walk(self, &mut false)
    }

    /// The width of the widest line between the first and the last forced line break, each printed on
    /// one line (0 when there are less than two breaks).
    pub fn inner_line_width(&self) -> usize {
        fn walk(d: &Doc, w: &mut usize, widest: &mut usize, lines: &mut usize) {
            match d {
                Doc::Text(s) => *w += cols(s),
                Doc::Verbatim(s) => *w += cols(s),
                Doc::Reserve(n) => *w += n,
                Doc::Line => *w += 1,
                Doc::HardLine | Doc::LineStart(_) => {
                    if *lines > 0 {
                        *widest = (*widest).max(*w);
                    }
                    *lines += 1;
                    *w = 0;
                }
                Doc::Concat(ps) | Doc::Fill(ps) => {
                    ps.iter().for_each(|p| walk(p, w, widest, lines));
                }
                Doc::Group(g) => walk(&g.contents, w, widest, lines),
                Doc::Indent(d)
                | Doc::Align(_, d)
                | Doc::Label(_, d)
                | Doc::Fallback(_, d)
                | Doc::Cap(_, d)
                | Doc::IndentIfBreak(_, d) => {
                    walk(d, w, widest, lines);
                }
                Doc::IfBreak { flat, .. } => walk(flat, w, widest, lines),
                Doc::Shared(s) => walk(&s.doc, w, widest, lines),
                _ => {}
            }
        }
        let (mut w, mut widest, mut lines) = (0, 0, 0);
        walk(self, &mut w, &mut widest, &mut lines);
        widest
    }

    /// The width of the document's last line printed on one line: what follows its last forced
    /// line break (comments above a header).
    pub fn tail_width(&self) -> usize {
        fn walk(d: &Doc, w: &mut usize) {
            match d {
                Doc::Text(s) => *w += cols(s),
                Doc::Verbatim(s) => *w += cols(s),
                Doc::Reserve(n) => *w += n,
                Doc::Line => *w += 1,
                Doc::HardLine | Doc::LineStart(_) => *w = 0,
                Doc::Concat(ps) | Doc::Fill(ps) => ps.iter().for_each(|p| walk(p, w)),
                Doc::Group(g) => walk(&g.contents, w),
                Doc::Indent(d)
                | Doc::Align(_, d)
                | Doc::Label(_, d)
                | Doc::Fallback(_, d)
                | Doc::Cap(_, d)
                | Doc::IndentIfBreak(_, d) => {
                    walk(d, w);
                }
                Doc::IfBreak { flat, .. } => walk(flat, w),
                Doc::Shared(s) => walk(&s.doc, w),
                _ => {}
            }
        }
        let mut w = 0;
        walk(self, &mut w);
        w
    }

    /// The document printed on one line: no group breaks, a line is a blank.
    pub fn flattened(self) -> Doc {
        crate::deep(|| match self {
            Doc::Line => lit(" "),
            Doc::SoftLine => Doc::Nil,
            Doc::Group(g) => g.contents.flattened(),
            Doc::IfBreak { flat, .. } => flat.flattened(),
            Doc::Concat(ps) | Doc::Fill(ps) => {
                Doc::Concat(ps.into_iter().map(Doc::flattened).collect())
            }
            Doc::Indent(d)
            | Doc::Align(_, d)
            | Doc::Label(_, d)
            | Doc::Fallback(_, d)
            | Doc::Cap(_, d)
            | Doc::IndentIfBreak(_, d) => d.flattened(),
            Doc::Shared(s) => s.doc.clone().flattened(),
            Doc::FitsBelow(f) => f.same_line().clone().flattened(),
            other => other,
        })
    }

    /// [`Doc::flattened`], `None` when the document holds a forced break, a comment waiting for
    /// the end of the line or text that is not printed as it is (a group that is broken, a
    /// hard line, verbatim text).
    pub fn try_flattened(self) -> Option<Doc> {
        crate::deep(|| {
            Some(match self {
                Doc::Nil | Doc::Text(_) | Doc::LineSuffixBoundary | Doc::SuffixInside => self,
                Doc::Line => lit(" "),
                Doc::SoftLine => Doc::Nil,
                Doc::Verbatim(_)
                | Doc::LineStart(_)
                | Doc::Outdent(..)
                | Doc::NewlineIfNeeded
                | Doc::HardLine
                | Doc::BreakParent
                | Doc::Reflow(..)
                | Doc::LineSuffix(_) => return None,
                Doc::Reserve(_) => self,
                Doc::Concat(parts) | Doc::Fill(parts) => Doc::Concat(
                    parts
                        .into_iter()
                        .map(Doc::try_flattened)
                        .collect::<Option<_>>()?,
                ),
                Doc::Group(g) if !g.broken => g.contents.try_flattened()?,
                Doc::Group(_) => return None,
                Doc::Cap(n, d) => {
                    let flat = d.try_flattened()?;
                    if flat.flat_width()? > n {
                        return None;
                    }
                    flat
                }
                Doc::Indent(d)
                | Doc::Align(_, d)
                | Doc::Label(_, d)
                | Doc::Fallback(_, d)
                | Doc::IndentIfBreak(_, d) => d.try_flattened()?,
                Doc::IfBreak { flat, .. } => flat.try_flattened()?,
                Doc::FitsBelow(f) => f.same_line().clone().try_flattened()?,
                Doc::Shared(s) if !s.forced => s.doc.clone().try_flattened()?,
                Doc::Shared(_) => return None,
            })
        })
    }

    /// Marks groups that contain a forced break as broken. The printer does this itself; call it
    /// directly only to inspect a document.
    pub fn propagate_breaks(&mut self) -> bool {
        match self {
            Doc::Nil
            | Doc::Text(_)
            | Doc::Verbatim(_)
            | Doc::Reflow(..)
            | Doc::Reserve(_)
            | Doc::Line
            | Doc::SoftLine
            | Doc::LineSuffixBoundary
            | Doc::SuffixInside => false,
            Doc::HardLine | Doc::BreakParent | Doc::LineStart(_) | Doc::NewlineIfNeeded => true,
            Doc::Shared(s) => s.forced,
            _ => crate::deep(|| self.propagate_breaks_in()),
        }
    }

    /// The document without its `BreakParent`s: a line comment inside no longer breaks the groups
    /// around it (hard lines still do), its text waits for the end of the line.
    pub fn without_break_parents(self) -> Doc {
        self.strip(false, false)
    }

    /// [`Doc::without_break_parents`], and groups that were broken on purpose are not (hard lines
    /// still break): the layout the document has when its source line breaks are not kept.
    pub fn unforced(self) -> Doc {
        self.strip(true, false)
    }

    /// [`Doc::without_break_parents`], and the widths the comments at the end of lines reserve do
    /// not count: the line is as wide as its code.
    pub fn without_comment_widths(self) -> Doc {
        self.strip(false, true)
    }

    fn strip(self, groups: bool, reserves: bool) -> Doc {
        crate::deep(|| match self {
            Doc::Shared(s) if groups => shared(s.doc.clone().strip(true, reserves)),
            Doc::BreakParent => Doc::Nil,
            Doc::Reserve(_) if reserves => Doc::Nil,
            Doc::Outdent(n, d) => Doc::Outdent(n, Box::new(d.strip(groups, reserves))),
            Doc::Indent(d) => Doc::Indent(Box::new(d.strip(groups, reserves))),
            Doc::Align(n, d) => Doc::Align(n, Box::new(d.strip(groups, reserves))),
            Doc::LineSuffix(d) => Doc::LineSuffix(Box::new(d.strip(groups, reserves))),
            // The outer group of a hugged argument was made broken by the layout, not by the source.
            Doc::Label(l, d) if l == HUGGED => match *d {
                Doc::Group(g) if groups => {
                    let broken = g.broken;
                    let Doc::Group(mut g) = Doc::Group(g).strip(true, reserves) else {
                        unreachable!("a group stays a group")
                    };
                    g.broken = broken;
                    Doc::Label(l, Box::new(Doc::Group(g)))
                }
                d => Doc::Label(l, Box::new(d.strip(groups, reserves))),
            },
            Doc::Label(l, d) => Doc::Label(l, Box::new(d.strip(groups, reserves))),
            Doc::Fallback(t, d) => Doc::Fallback(t, Box::new(d.strip(groups, reserves))),
            Doc::Cap(n, d) => Doc::Cap(n, Box::new(d.strip(groups, reserves))),
            Doc::IndentIfBreak(id, d) => {
                Doc::IndentIfBreak(id, Box::new(d.strip(groups, reserves)))
            }
            Doc::Concat(parts) => Doc::Concat(
                parts
                    .into_iter()
                    .map(|d| d.strip(groups, reserves))
                    .collect(),
            ),
            Doc::Fill(parts) => Doc::Fill(
                parts
                    .into_iter()
                    .map(|d| d.strip(groups, reserves))
                    .collect(),
            ),
            Doc::IfBreak {
                broken,
                flat,
                group,
            } => Doc::IfBreak {
                broken: Box::new(broken.strip(groups, reserves)),
                flat: Box::new(flat.strip(groups, reserves)),
                group,
            },
            Doc::Group(g) => {
                let Group {
                    contents,
                    states,
                    broken,
                    id,
                } = *g;
                Doc::Group(Box::new(Group {
                    contents: contents.strip(groups, reserves),
                    states: states
                        .into_iter()
                        .map(|d| d.strip(groups, reserves))
                        .collect(),
                    broken: broken && !groups,
                    id,
                }))
            }
            other => other,
        })
    }

    /// Drops the document without recursing: dropping a deep one the usual way uses a stack
    /// frame per level.
    pub fn dispose(self) {
        let mut pending = vec![self];
        while let Some(doc) = pending.pop() {
            match doc {
                Doc::Outdent(_, d)
                | Doc::Indent(d)
                | Doc::Align(_, d)
                | Doc::LineSuffix(d)
                | Doc::Label(_, d)
                | Doc::Fallback(_, d)
                | Doc::Cap(_, d)
                | Doc::IndentIfBreak(_, d) => pending.push(*d),
                Doc::IfBreak { broken, flat, .. } => pending.extend([*broken, *flat]),
                Doc::Concat(parts) | Doc::Fill(parts) => pending.extend(parts),
                Doc::Group(g) => {
                    let g = *g;
                    pending.push(g.contents);
                    pending.extend(g.states);
                }
                Doc::Shared(s) => {
                    if let Ok(s) = Arc::try_unwrap(s) {
                        pending.push(s.doc);
                    }
                }
                _ => {}
            }
        }
    }

    fn propagate_breaks_in(&mut self) -> bool {
        match self {
            Doc::HardLine | Doc::BreakParent | Doc::LineStart(_) | Doc::NewlineIfNeeded => true,
            Doc::Outdent(_, d) => {
                d.propagate_breaks();
                true
            }
            Doc::Nil
            | Doc::Text(_)
            | Doc::Verbatim(_)
            | Doc::Reflow(..)
            | Doc::Reserve(_)
            | Doc::Line
            | Doc::SoftLine
            | Doc::LineSuffixBoundary
            | Doc::SuffixInside => false,
            Doc::Shared(s) => s.forced,
            Doc::Label(_, d) | Doc::Fallback(_, d) | Doc::Cap(_, d) | Doc::IndentIfBreak(_, d) => {
                d.propagate_breaks()
            }
            Doc::Concat(parts) | Doc::Fill(parts) => parts
                .iter_mut()
                .fold(false, |forced, d| d.propagate_breaks() | forced),
            Doc::Indent(d) | Doc::Align(_, d) | Doc::LineSuffix(d) => d.propagate_breaks(),
            // (either may be chosen: a break forces the parent when both have one)
            Doc::FitsBelow(f) => f.fits.propagate_breaks() & f.otherwise.propagate_breaks(),
            Doc::IfBreak {
                broken,
                flat,
                group,
            } => {
                // (a branch that waits for the break of another group, which is the head of a
                // condition, does not force this one)
                let (b, f) = (broken.propagate_breaks(), flat.propagate_breaks());
                if group.is_some_and(|id| id.0 <= u32::MAX - 16) {
                    f
                } else {
                    b | f
                }
            }
            Doc::Group(g) => {
                let forced = g.contents.propagate_breaks();
                let mut every_candidate = !g.states.is_empty();
                for s in &mut g.states {
                    every_candidate &= s.propagate_breaks();
                }
                // A conditional group picks among its candidates, so a forced break inside one
                // does not force the group itself. When every candidate has one, whichever is
                // chosen breaks the parent.
                if forced && g.states.is_empty() {
                    g.broken = true;
                }
                g.broken || every_candidate
            }
        }
    }
}

impl From<&str> for Doc {
    fn from(s: &str) -> Doc {
        text(s)
    }
}

impl From<String> for Doc {
    fn from(s: String) -> Doc {
        Doc::Text(Cow::Owned(s))
    }
}

pub fn nil() -> Doc {
    Doc::Nil
}

pub fn text(s: impl Into<String>) -> Doc {
    let s = s.into();
    if s.is_empty() {
        Doc::Nil
    } else {
        Doc::Text(Cow::Owned(s))
    }
}

/// Text that is a string literal: no allocation, however often the document clones it.
pub fn lit(s: &'static str) -> Doc {
    if s.is_empty() {
        Doc::Nil
    } else {
        Doc::Text(Cow::Borrowed(s))
    }
}

/// Text copied from a source: a single ASCII character (most punctuation) is shared, anything
/// else is copied.
pub fn snippet(s: &str) -> Doc {
    static ASCII: [u8; 128] = {
        let mut table = [0u8; 128];
        let mut i = 0;
        while i < 128 {
            table[i] = i as u8;
            i += 1;
        }
        table
    };
    match s.as_bytes() {
        [] => Doc::Nil,
        &[b] if b < 128 => match std::str::from_utf8(&ASCII[b as usize..b as usize + 1]) {
            Ok(shared) => Doc::Text(Cow::Borrowed(shared)),
            Err(_) => text(s),
        },
        _ => text(s),
    }
}

/// See [`Doc::NewlineIfNeeded`].
pub fn newline_if_needed() -> Doc {
    Doc::NewlineIfNeeded
}

/// See [`Doc::LineStart`].
pub fn line_start(s: impl Into<String>) -> Doc {
    Doc::LineStart(s.into())
}

/// See [`Doc::Verbatim`].
pub fn verbatim(s: impl Into<String>) -> Doc {
    let s = s.into();
    if s.is_empty() {
        Doc::Nil
    } else {
        Doc::Verbatim(s)
    }
}

pub fn line() -> Doc {
    Doc::Line
}

pub fn softline() -> Doc {
    Doc::SoftLine
}

pub fn hardline() -> Doc {
    Doc::HardLine
}

pub fn break_parent() -> Doc {
    Doc::BreakParent
}

pub fn concat(parts: Vec<Doc>) -> Doc {
    Doc::Concat(parts)
}

/// The parts that are not empty in a row: nothing for none, the part itself for one (no list is
/// allocated for the usual case of an empty comment slot around a text).
pub fn concat_present<const N: usize>(parts: [Doc; N]) -> Doc {
    let mut present = parts.into_iter().filter(|d| !d.is_nil());
    match (present.next(), present.next()) {
        (None, _) => Doc::Nil,
        (Some(only), None) => only,
        (Some(a), Some(b)) => Doc::Concat([a, b].into_iter().chain(present).collect()),
    }
}

pub fn group(contents: Doc) -> Doc {
    Doc::Group(Box::new(Group {
        contents,
        states: Vec::new(),
        broken: false,
        id: None,
    }))
}

/// A group other documents can ask about with [`indent_if_break`].
pub fn group_with_id(id: GroupId, contents: Doc) -> Doc {
    Doc::Group(Box::new(Group {
        contents,
        states: Vec::new(),
        broken: false,
        id: Some(id),
    }))
}

/// `contents`, indented when the group `id` (printed before it) broke.
pub fn indent_if_break(id: GroupId, contents: Doc) -> Doc {
    Doc::IndentIfBreak(id, Box::new(contents))
}

/// Makes `d` cheap to clone. Layouts that offer several candidates (`conditional_group`) build
/// each from the same parts; without sharing, every nesting level would copy its parts once more
/// per candidate.
pub fn shared(mut d: Doc) -> Doc {
    if matches!(d, Doc::Nil | Doc::Text(_) | Doc::Shared(_)) {
        return d;
    }
    let forced = d.propagate_breaks();
    Doc::Shared(Arc::new(SharedDoc { doc: d, forced }))
}

/// A group that is broken regardless of whether it fits.
/// A group that is broken when `broken`.
pub fn group_broken_if(broken: bool, contents: Doc) -> Doc {
    if broken {
        group_broken(contents)
    } else {
        group(contents)
    }
}

/// A group that is broken, with an id the documents after it can ask about.
pub fn group_broken_with_id(id: GroupId, contents: Doc) -> Doc {
    Doc::Group(Box::new(Group {
        contents,
        states: Vec::new(),
        broken: true,
        id: Some(id),
    }))
}

pub fn group_broken(contents: Doc) -> Doc {
    Doc::Group(Box::new(Group {
        contents,
        states: Vec::new(),
        broken: true,
        id: None,
    }))
}

/// Tries each candidate in order and keeps the first that fits (the last if none does). A
/// candidate is tried flat, but may contain its own forced breaks, which is how a candidate such
/// as "hug the last argument" is expressed.
pub fn conditional_group(candidates: Vec<Doc>) -> Doc {
    assert!(
        !candidates.is_empty(),
        "conditional_group needs a candidate"
    );
    let states: Vec<Doc> = candidates.into_iter().map(shared).collect();
    Doc::Group(Box::new(Group {
        contents: states[0].clone(),
        states,
        broken: false,
        id: None,
    }))
}

pub fn indent(d: Doc) -> Doc {
    Doc::Indent(Box::new(d))
}

pub fn outdent(levels: usize, d: Doc) -> Doc {
    Doc::Outdent(Outdent::Levels(levels), Box::new(d))
}

/// `d` on a line that starts `columns` columns left of the current indentation.
pub fn outdent_columns(columns: usize, d: Doc) -> Doc {
    Doc::Outdent(Outdent::Columns(columns), Box::new(d))
}

/// `d` on a line of its own, under the comment that ended the line before.
pub fn outdent_to_suffix(d: Doc, source_column: usize) -> Doc {
    Doc::Outdent(Outdent::Suffix(source_column), Box::new(d))
}

/// The `spaces` of [`align`] that mean "the column where the contents start".
pub const ALIGN_TO_COLUMN: usize = usize::MAX;

/// A flag on the `spaces` of [`align`]: they count from the indentation of the line the contents
/// start on, not from the indentation the contents are in.
pub const ALIGN_FROM_LINE: usize = 1 << (usize::BITS - 2);

/// A flag on the `spaces` of [`align`]: the contents are indented that many columns less than the
/// indentation they are in (a body that counts from the statement, not from a hanging line).
pub const ALIGN_BACK: usize = 1 << (usize::BITS - 3);

/// A flag on the `spaces` of [`align`]: they count from the deeper of the indentation the contents
/// are in and the indentation of the line they start on (a list on a hanging line counts from
/// that line, one inside lines aligned to a column from the column).
pub const ALIGN_FROM_DEEPER: usize = 1 << (usize::BITS - 4);

pub fn align(spaces: usize, d: Doc) -> Doc {
    Doc::Align(spaces, Box::new(d))
}

pub fn if_break(broken: Doc, flat: Doc) -> Doc {
    Doc::IfBreak {
        broken: Box::new(broken),
        flat: Box::new(flat),
        group: None,
    }
}

/// `broken` if the group `id` (printed before it) broke, else `flat`.
pub fn if_break_in(id: GroupId, broken: Doc, flat: Doc) -> Doc {
    Doc::IfBreak {
        broken: Box::new(broken),
        flat: Box::new(flat),
        group: Some(id),
    }
}

/// The label of a block body that stays on the line of its head when it fits (`{ return x; }`):
/// [`Doc::width_to_hardline`] ends at its `{`.
pub const SHORT_BODY: &str = "short-body";

/// The label of blanks that line up a cell: with tabs for alignment they are tabs up to the last tab
/// stop and spaces for the rest.
pub const PAD: &str = "pad";

/// `n` blank columns that line up a cell (see [`PAD`]).
pub fn pad(n: usize) -> Doc {
    label(PAD, text(" ".repeat(n)))
}

/// The tag of the broken group of a hugged argument: [`Doc::unforced`] keeps it broken.
pub const HUGGED: &str = "hugged-argument";

/// See [`Doc::Fallback`].
pub fn fallback(source: &str, d: Doc) -> Doc {
    Doc::Fallback(Arc::from(source), Box::new(d))
}

/// The label of [`statement_end`].
pub const STATEMENT_END: &str = "statement-end";

/// Marks the end of a statement: a line comment that follows the statement's last line after the
/// comment of that line stands at the statement's indent (a comment of a line that goes on with
/// the statement stands at the deeper indent of its argument or operand).
pub fn statement_end() -> Doc {
    // (one document per thread: a statement costs a reference count, not an allocation)
    thread_local! {
        static END: Arc<SharedDoc> = Arc::new(SharedDoc {
            doc: label(STATEMENT_END, Doc::Nil),
            forced: false,
        });
    }
    Doc::Shared(END.with(Arc::clone))
}

/// The label of [`closer_break`].
pub const CLOSER_BREAK: &str = "closer-break";

/// A hard line, unless the line before it ends in closing brackets only (`)`, `]`, `}`, `?`,
/// `>`, blanks): then a blank (rustfmt's `last_line_extendable`: the brace of a `match` or `if`
/// stays behind the closing line of its head).
pub fn closer_break() -> Doc {
    label(CLOSER_BREAK, hardline())
}

/// The label of [`closer_break_strict`].
pub const CLOSER_BREAK_STRICT: &str = "closer-break-strict";

/// [`closer_break`] where the line before must be closing brackets only (`)`, `]`, `}`), not a
/// `?` or `>`, and start in the column of the line after the break: rustfmt's `else` of a `let`
/// stays behind a `})` that stands under the `let`, not behind `})?` or an indented `})`.
pub fn closer_break_strict() -> Doc {
    label(CLOSER_BREAK_STRICT, hardline())
}

/// See [`Doc::Cap`].
pub fn cap(columns: usize, d: Doc) -> Doc {
    Doc::Cap(columns, Box::new(d))
}

/// See [`Doc::Label`].
pub fn label(tag: &'static str, d: Doc) -> Doc {
    Doc::Label(tag, Box::new(d))
}

/// See [`Doc::FitsBelow`]: `fits` when `width` columns fit `levels` levels below the current
/// indentation, else `otherwise`.
pub fn fits_below(levels: usize, width: usize, fits: Doc, otherwise: Doc) -> Doc {
    Doc::FitsBelow(Box::new(FitsBelow {
        levels,
        probe: Doc::Reserve(width),
        fits,
        otherwise,
        prefer: false,
    }))
}

/// `same_line` as it prints behind what is on the line, or `below` (starting with its own line
/// break): rustfmt's choice of a right side. The first stands when it is one line; else the
/// second when it is one line, has fewer lines (two or more), or its first line does not end
/// in the opening bracket the first one's does, and it fits the width.
pub fn prefer_below(same_line: Doc, below: Doc) -> Doc {
    Doc::FitsBelow(Box::new(FitsBelow {
        levels: 0,
        probe: Doc::Nil,
        fits: below,
        otherwise: same_line,
        prefer: true,
    }))
}

/// `FitsBelow::levels` of a probe measured from the column the printer is at, not from an indentation level.
pub const AT_CURSOR: usize = usize::MAX;

/// See [`Doc::FitsBelow`]: `fits` when `width` columns fit behind the text printed so far on the line (the
/// decision reads the output column, whatever the source looked like), else `otherwise`.
pub fn fits_at_cursor(width: usize, fits: Doc, otherwise: Doc) -> Doc {
    fits_below(AT_CURSOR, width, fits, otherwise)
}

/// [`fits_at_cursor`] for a probe that is a whole line: what follows the document on its line does not count.
pub fn fits_at_cursor_line(width: usize, fits: Doc, otherwise: Doc) -> Doc {
    fits_below_line(AT_CURSOR, width, fits, otherwise)
}

/// [`fits_below`] for a probe that is a whole line: what follows the document on its line does not
/// count (the line ends with the probe).
pub fn fits_below_line(levels: usize, width: usize, fits: Doc, otherwise: Doc) -> Doc {
    Doc::FitsBelow(Box::new(FitsBelow {
        levels,
        probe: Doc::Concat(vec![Doc::Reserve(width), Doc::HardLine]),
        fits,
        otherwise,
        prefer: false,
    }))
}

/// `d` laid out for itself: flat when it fits on its line without what follows, else as it is.
pub fn fits_alone(d: Doc) -> Doc {
    match (d.flat_width(), d.clone().try_flattened()) {
        (Some(w), Some(flat)) => fits_at_cursor_line(w, flat, d),
        _ => d,
    }
}

/// `flat` when it fits within `width` columns on the line, else `normal`.
pub fn one_line_within(width: usize, flat: Doc, normal: Doc) -> Doc {
    conditional_group(vec![cap(width, flat), normal])
}

/// See [`Doc::Reflow`].
pub fn reflow(text: impl Into<String>, limit: usize) -> Doc {
    Doc::Reflow(Box::new((text.into(), limit)))
}

/// See [`Doc::Reserve`].
pub fn reserve(columns: usize) -> Doc {
    Doc::Reserve(columns)
}

/// See [`Doc::LineSuffixBoundary`].
pub fn line_suffix_boundary() -> Doc {
    Doc::LineSuffixBoundary
}

/// See [`Doc::SuffixInside`].
pub fn suffix_inside() -> Doc {
    Doc::SuffixInside
}

pub fn fill(parts: Vec<Doc>) -> Doc {
    Doc::Fill(parts)
}

pub fn line_suffix(d: Doc) -> Doc {
    Doc::LineSuffix(Box::new(d))
}

/// `parts` separated by `sep`.
pub fn join(sep: &Doc, parts: impl IntoIterator<Item = Doc>) -> Doc {
    let mut out = Vec::new();
    for (i, p) in parts.into_iter().enumerate() {
        if i > 0 {
            out.push(sep.clone());
        }
        out.push(p);
    }
    Doc::Concat(out)
}

/// The columns of a text: the zero-width mark of an aligned comment's gap (`comments::GAP_MARK`) has none.
fn cols(s: &str) -> usize {
    if s.contains(crate::comments::MARK) {
        s.chars().filter(|&c| c != crate::comments::MARK).count()
    } else {
        s.chars().count()
    }
}
