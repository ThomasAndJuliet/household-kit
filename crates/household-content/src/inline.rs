// SPDX-License-Identifier: GPL-3.0-only

//! Inline content: a short text, such as a title or a label, read with the same
//! inline rules as a message's text (18 Nov) — emphasis, code spans, links,
//! maths — while what would make a block of it (`# `, `- `, `> `, a fence)
//! stays as it was written, as in a one-line control it has no block to make.
//! Every run of it keeps its source range, so the text can be edited as written
//! and copied as written.

use std::ops::Range;

use crate::Dialect;
use crate::display::{Look, Object};
use crate::syntax::{InlineKind, Leaf, LeafKind, MarkOf, analyse_in};

/// A run of inline content: its source, what it shows, how it looks, and
/// the formula or box drawn in its place, if one is
#[derive(Clone, Debug, PartialEq)]
pub struct InlineRun {
    pub src: Range<usize>,
    pub shown: Range<usize>,
    pub look: Look,
    /// Drawn in place of the run's shown text (a single
    /// [`crate::display::OBJECT`])
    pub object: Option<Object>,
    /// The address of the link it is in
    pub link: Option<String>,
}

impl InlineRun {
    /// Whether it shows its source byte by byte: no formula, and no entity
    fn is_as_written(&self) -> bool {
        self.object.is_none() && self.src.len() == self.shown.len()
    }
}

/// A short text as it shows
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InlineContent {
    source: String,
    shown: String,
    runs: Vec<InlineRun>,
}

impl InlineContent {
    /// `text` as it is: nothing interpreted (a file name, a password's
    /// label)
    pub fn literal(text: &str) -> Self {
        InlineContent {
            source: text.to_string(),
            shown: text.to_string(),
            runs: vec![InlineRun {
                src: 0..text.len(),
                shown: 0..text.len(),
                look: Look::default(),
                object: None,
                link: None,
            }],
        }
    }

    /// `text` read as inline Markdown with maths
    pub fn parse(text: &str) -> Self {
        let analysis = analyse_in(text, Dialect::Chat);
        let mut content = InlineContent {
            source: text.to_string(),
            ..Self::default()
        };
        let mut at = 0;
        for leaf in &analysis.leaves {
            // What lies between leaves (a line break) as it is
            if leaf.range.start > at {
                content.push(at..leaf.range.start, Look::default(), None, None);
            }
            content.leaf(leaf);
            at = at.max(leaf.range.end);
        }
        if at < text.len() {
            content.push(at..text.len(), Look::default(), None, None);
        }
        content
    }

    /// The text as written
    pub fn source(&self) -> &str {
        &self.source
    }

    /// The text as it shows, an object's place an [`crate::display::OBJECT`]
    pub fn shown(&self) -> &str {
        &self.shown
    }

    pub fn runs(&self) -> &[InlineRun] {
        &self.runs
    }

    /// Where the place `src` of the source shows. Source that is hidden shows where the
    /// next run starts, as [`crate::display::Shown::to_shown`] has it.
    pub fn to_shown(&self, src: usize) -> usize {
        for run in &self.runs {
            if src < run.src.start {
                return run.shown.start;
            }
            if src <= run.src.end {
                return match run.is_as_written() {
                    true => run.shown.start + (src - run.src.start),
                    false if src == run.src.end => run.shown.end,
                    false => run.shown.start,
                };
            }
        }
        self.shown.len()
    }

    /// The place of the source that is shown at `shown`. Where two runs meet, the start
    /// of the later if `after`, else the end of the earlier. A place in what is shown for
    /// other source, a formula or an entity, is the start of that.
    pub fn to_source(&self, shown: usize, after: bool) -> usize {
        let mut found = 0;
        for run in &self.runs {
            if shown < run.shown.start {
                break;
            }
            found = match run.is_as_written() {
                _ if shown >= run.shown.end => run.src.end,
                true => run.src.start + (shown - run.shown.start),
                false => run.src.start,
            };
            if shown < run.shown.end || (!after && shown == run.shown.end) {
                break;
            }
        }
        found
    }

    /// The words of `passage`, a range of the source, as they are copied: as they show,
    /// and a formula that the passage has any of as its LaTeX, whole.
    pub fn words(&self, passage: Range<usize>) -> String {
        let mut words = String::new();
        for run in &self.runs {
            let (start, end) = (
                passage.start.max(run.src.start),
                passage.end.min(run.src.end),
            );
            if start >= end {
                continue;
            }
            if let Some(Object::Math(latex)) = &run.object {
                words.extend(["$", latex, "$"]);
                continue;
            }
            let shown = match run.is_as_written() {
                true => self.source.get(start..end),
                false => self.shown.get(run.shown.clone()),
            };
            words.push_str(shown.unwrap_or_default());
        }
        words
    }

    #[cfg_attr(
        not(test),
        expect(
            clippy::string_slice,
            reason = "the content crate's types: what a range or a leaf is of"
        )
    )]
    fn push(
        &mut self,
        src: Range<usize>,
        look: Look,
        object: Option<Object>,
        link: Option<String>,
    ) {
        if src.is_empty() {
            return;
        }
        let start = self.shown.len();
        match &object {
            Some(_) => self.shown.push(crate::display::OBJECT),
            None => self.shown.push_str(&self.source[src.clone()]),
        }
        let shown = start..self.shown.len();
        if object.is_none()
            && let Some(last) = self.runs.last_mut()
            && last.is_as_written()
            && last.look == look
            && last.link == link
            && last.src.end == src.start
        {
            last.src.end = src.end;
            last.shown.end = shown.end;
            return;
        }
        self.runs.push(InlineRun {
            src,
            shown,
            look,
            object,
            link,
        });
    }

    /// A leaf's text: its inline markup hidden, all else as written
    fn leaf(&mut self, leaf: &Leaf) {
        let text = leaf.range.clone();
        if let LeafKind::Math { latex } = &leaf.kind {
            let look = Look::default();
            self.push(
                text,
                look,
                Some(Object::Math(latex.trim().to_string())),
                None,
            );
            return;
        }
        if !matches!(
            leaf.kind,
            LeafKind::Paragraph | LeafKind::Heading(_) | LeafKind::Image { .. }
        ) {
            self.push(text, Look::default(), None, None);
            return;
        }
        // Inline markup: marks an inline element reveals (`**`, a link's
        // brackets and address, a backslash), not the block's own (`# `)
        let hidden = |at: usize| {
            leaf.marks
                .iter()
                .any(|m| m.of == MarkOf::Element && m.range.start <= at && at < m.range.end)
        };
        let mut cuts: Vec<usize> = vec![text.start, text.end];
        for m in &leaf.marks {
            cuts.extend([m.range.start, m.range.end]);
        }
        for i in &leaf.inlines {
            cuts.extend([i.range.start, i.range.end]);
        }
        cuts.retain(|c| text.start <= *c && *c <= text.end);
        cuts.sort_unstable();
        cuts.dedup();
        let mut done_until = text.start;
        for (&start, &end) in cuts.iter().zip(cuts.iter().skip(1)) {
            let seg = start..end;
            if seg.start < done_until || hidden(seg.start) {
                continue;
            }
            let replaced = leaf.inlines.iter().find(|i| {
                i.kind.is_replaced() && i.range.start <= seg.start && seg.end <= i.range.end
            });
            let (look, link) = look_at(leaf, seg.start);
            match replaced.map(|i| (&i.kind, i.range.clone())) {
                Some((InlineKind::Math { latex, .. }, range)) => {
                    self.push(
                        range.clone(),
                        look,
                        Some(Object::Math(latex.trim().to_string())),
                        link,
                    );
                    done_until = range.end;
                }
                Some((InlineKind::Entity { text: reads }, range)) => {
                    let start = self.shown.len();
                    self.shown.push_str(reads);
                    self.runs.push(InlineRun {
                        src: range.clone(),
                        shown: start..self.shown.len(),
                        look,
                        object: None,
                        link,
                    });
                    done_until = range.end;
                }
                // A task's box is block syntax: as written
                _ => self.push(seg, look, None, link),
            }
        }
    }
}

/// How the text at `at` looks, and the link it is in
fn look_at(leaf: &Leaf, at: usize) -> (Look, Option<String>) {
    let mut look = Look::default();
    let mut link = None;
    for element in leaf
        .inlines
        .iter()
        .filter(|i| i.range.start <= at && at < i.range.end)
    {
        match &element.kind {
            InlineKind::Emphasis => look.italic = true,
            InlineKind::Strong => look.bold = true,
            InlineKind::Strikethrough => look.strike = true,
            InlineKind::Code => look.code = true,
            InlineKind::Link { url } => {
                look.link = true;
                link = Some(url.clone());
            }
            InlineKind::Footnote => look.sup = true,
            _ => {}
        }
    }
    (look, link)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown_runs(c: &InlineContent) -> Vec<(String, Look)> {
        c.runs()
            .iter()
            .map(|r| (c.shown()[r.shown.clone()].to_string(), r.look))
            .collect()
    }

    /// Every shown place comes from a place of the source that shows there, and the words
    /// of two passages end to end are the words of both, but inside a formula
    #[test]
    fn a_place_goes_to_the_source_and_back() {
        let text = "Fix `$PATH` for $x^2$ &amp; **speed** now";
        let c = InlineContent::parse(text);
        for shown in 0..=c.shown().len() {
            for after in [false, true] {
                let source = c.to_source(shown, after);
                let back = c.to_shown(source);
                let atomic = c.runs().iter().any(|run| {
                    !run.is_as_written() && run.shown.start <= back && shown <= run.shown.end
                });
                assert!(back == shown || atomic, "{shown} {source} {back}");
            }
        }
        assert_eq!(c.words(0..text.len()), "Fix $PATH for $x^2$ & speed now");
        let formula = text.find("$x").expect("a formula");
        for at in (0..text.len()).filter(|at| !(formula..formula + 11).contains(at)) {
            let both = c.words(0..at) + &c.words(at..text.len());
            assert_eq!(both, c.words(0..text.len()), "{at}");
        }
        assert_eq!(c.words(formula + 1..formula + 2), "$x^2$");
    }

    /// D2's example: maths and code spans are read, as is `**speed**`, as
    /// body text reads them
    #[test]
    fn a_title_reads_as_body_text_reads() {
        let c = InlineContent::parse("Fix `$PATH` handling for $\\mathrm{SL}_n$ and **speed**");
        let runs = shown_runs(&c);
        assert_eq!(c.shown(), "Fix $PATH handling for x and speed");
        assert!(runs.iter().any(|(t, l)| t == "$PATH" && l.code), "{runs:?}");
        assert!(runs.iter().any(|(t, l)| t == "speed" && l.bold), "{runs:?}");
        let math: Vec<&InlineRun> = c.runs().iter().filter(|r| r.object.is_some()).collect();
        assert_eq!(math.len(), 1);
        assert_eq!(math[0].object, Some(Object::Math("\\mathrm{SL}_n".into())));
        assert_eq!(&c.source()[math[0].src.clone()], "$\\mathrm{SL}_n$");
    }

    /// An element that is the whole text hides its marks as one with words
    /// round it does: they are the element's, though it is as long as the
    /// block. A block's own marks stay, also beside such an element
    #[test]
    fn an_element_that_is_the_whole_text_hides_its_marks() {
        for (text, shown) in [
            ("`diameter`", "diameter"),
            ("**strong**", "strong"),
            ("*so*", "so"),
            ("***both***", "both"),
            ("~~struck~~", "struck"),
            ("[link](https://example.org)", "link"),
            // An image shows its description, as one beside words does
            ("![a graph](graph.png)", "a graph"),
            ("See ![a graph](graph.png)", "See a graph"),
            // An escape is an element too, of a backslash and what it escapes
            ("\\*", "*"),
            ("\\#", "#"),
            ("\\# not a heading", "# not a heading"),
            // The break's spaces are the break's own, in an element or not
            ("**two  \nlines**", "two\nlines"),
            ("two  \nlines", "two\nlines"),
            ("# `diameter`", "# diameter"),
            ("# **strong** #", "# strong #"),
            // An escape is its own in a heading too, wherever it stands
            ("# a \\* b", "# a * b"),
            ("# \\* b", "# * b"),
            ("a \\* b\n===", "a * b\n==="),
            ("\\* a\n\\# b\n===", "* a\n# b\n==="),
        ] {
            assert_eq!(InlineContent::parse(text).shown(), shown, "{text:?}");
        }
        let c = InlineContent::parse("`diameter`");
        assert_eq!(c.runs().len(), 1);
        assert!(c.runs()[0].look.code);
    }

    /// In a one-line control a block's syntax has no block to make
    #[test]
    fn block_syntax_stays_as_written() {
        for title in [
            "# Not a heading",
            "- not a list",
            "> not a quote",
            "1. not a list",
            "---",
        ] {
            assert_eq!(InlineContent::parse(title).shown(), title, "{title:?}");
        }
        let c = InlineContent::parse("## Bound for $\\mathrm{SL}_n$");
        assert_eq!(c.shown(), "## Bound for x");
        let c = InlineContent::parse("A [link](https://example.org) here");
        assert_eq!(c.shown(), "A link here");
        assert!(
            c.runs()
                .iter()
                .any(|r| r.link.as_deref() == Some("https://example.org"))
        );
    }

    #[test]
    fn literal_content_is_its_text() {
        let c = InlineContent::literal("Diameter of $\\mathrm{SL}_n(F)$");
        assert_eq!(c.shown(), c.source());
        assert_eq!(c.runs().len(), 1);
    }

    #[test]
    fn display_maths_in_a_title_is_a_formula() {
        let c = InlineContent::parse("\\[x^2\\]");
        assert_eq!(c.shown(), "x");
        assert_eq!(c.runs()[0].object, Some(Object::Math("x^2".into())));
    }
}
