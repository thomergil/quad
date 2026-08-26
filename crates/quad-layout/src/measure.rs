//! Size classes: the box is sized first and the text is fitted into it (section 4.2).
//!
//! This is the inverse of the mainstream tools, and it is what makes every box of a kind
//! identical. It is also the only stage that measures text, so the run each label was measured
//! as travels onward to the backends rather than being worked out again.

use icu_segmenter::LineSegmenter;
use quad_model::{Conflict, ConflictKind, Document, KindId, TextLine};
use quad_syntax::Shape;
use quad_theme::{to_units, Metrics, Theme};

/// The document with a size class settled for every kind, and every label fitted to it.
#[derive(Clone, Debug)]
pub struct Sized {
    pub document: Document,
    pub theme: Theme,
    /// The track span each kind settled on, indexed by [`KindId`].
    pub span_of_kind: Vec<i32>,
    /// The fitted lines of each node's label, indexed by `NodeId`.
    pub lines: Vec<Vec<TextLine>>,
    /// Each edge's label, measured at the size an edge label is drawn at, indexed by `EdgeId`.
    ///
    /// It is measured here because this is the stage that measures text: a backend that sized
    /// the panel behind a label from a character count would be guessing at what it draws.
    pub edge_labels: Vec<Option<quad_theme::ShapedRun>>,
    /// Each group's label and each lane's title, measured at the same size, indexed by `GroupId`
    /// and `LaneId`. A region and a band are named the way an edge is: an annotation on the
    /// drawing rather than another node in it.
    pub group_labels: Vec<Option<quad_theme::ShapedRun>>,
    pub lane_labels: Vec<Option<quad_theme::ShapedRun>>,
    /// The diagram's own title, measured at the size the theme sets a title in, and `None` for a
    /// diagram that does not name itself.
    pub title: Option<quad_theme::ShapedRun>,
    /// The way the face identified itself, carried so I7 can attribute a byte difference.
    pub face_identity: String,
}

impl Sized {
    pub fn span_of(&self, kind: KindId) -> i32 {
        self.span_of_kind[kind.index()]
    }
}

/// Measures every label and settles each kind's size class.
///
/// Each node takes the smallest span its kind allows that holds its label; the kind is then
/// promoted to the largest span any of its members needed, and every label is fitted again in
/// the box it will actually be drawn in.
pub fn measure(
    document: Document,
    theme: &Theme,
    metrics: &dyn Metrics,
) -> Result<Sized, Conflict> {
    let breaker = LineSegmenter::new_auto(Default::default());
    let fitter = Fitter { theme, metrics, breaker };

    let mut needed = vec![0i32; document.kinds.len()];
    for node in &document.nodes {
        let kind = document.kind(node.kind);
        let span = kind
            .spans
            .iter()
            .copied()
            .find(|&span| fitter.fit(&node.label, kind.shape, span).is_some())
            .ok_or_else(|| {
                Conflict::new(
                    ConflictKind::LabelTooLongForKind {
                        kind: kind.name.clone(),
                        node: node.name.clone(),
                    },
                    kind.span,
                    node.span,
                )
            })?;
        let slot = &mut needed[node.kind.index()];
        *slot = (*slot).max(span);
    }

    let span_of_kind: Vec<i32> = document
        .kinds
        .iter()
        .enumerate()
        .map(|(index, kind)| if needed[index] == 0 { kind.spans[0] } else { needed[index] })
        .collect();

    let lines = document
        .nodes
        .iter()
        .map(|node| {
            let kind = document.kind(node.kind);
            fitter
                .fit(&node.label, kind.shape, span_of_kind[node.kind.index()])
                .expect("the promoted span is at least the span that already fitted")
        })
        .collect();

    let edge_labels = document
        .edges
        .iter()
        .map(|edge| edge.label.as_ref().map(|text| metrics.shape(text, theme.label_size)))
        .collect();

    let annotation = |lines: &[String]| {
        (!lines.is_empty()).then(|| metrics.shape(&lines.join(" "), theme.label_size))
    };
    let group_labels = document.groups.iter().map(|group| annotation(&group.label)).collect();
    let lane_labels = document.lanes.iter().map(|lane| annotation(&lane.label)).collect();
    // A name of no words is no name: `diagram ""` gets the band, the page height and the empty
    // run a diagram that never named itself does not.
    let title = document
        .title
        .as_ref()
        .filter(|text| !text.is_empty())
        .map(|text| metrics.shape(text, theme.title_size));

    Ok(Sized {
        edge_labels,
        group_labels,
        lane_labels,
        title,
        face_identity: metrics.identity(),
        theme: theme.clone(),
        span_of_kind,
        lines,
        document,
    })
}

/// Fits a label into the rectangle a shape leaves inside a footprint.
struct Fitter<'a> {
    theme: &'a Theme,
    metrics: &'a dyn Metrics,
    /// The compiled UAX #14 data is static, so it outlives any one call.
    breaker: icu_segmenter::LineSegmenterBorrowed<'static>,
}

impl Fitter<'_> {
    /// The fitted lines, or `None` where the label does not fit this span.
    fn fit(&self, label: &[String], shape: Shape, span: i32) -> Option<Vec<TextLine>> {
        let grid = &self.theme.grid;
        let percent = shape.inscribed_width_percent();
        let footprint = grid.column_pitch() * span - grid.gutter;
        let width = quad_geom::Units(footprint.get() * percent / 100);
        let height = quad_geom::Units(grid.cell_height.get() * percent / 100);

        let line_height = to_units(grid, self.metrics.line_height(self.theme.face_size));
        let room = if line_height.get() > 0 {
            (height.get() / line_height.get()).max(1) as usize
        } else {
            1
        };

        let mut fitted = Vec::new();
        for line in label {
            fitted.extend(self.wrap(line, width)?);
        }
        (fitted.len() <= room).then_some(fitted)
    }

    /// Greedy fill across UAX #14 break opportunities.
    ///
    /// The author's own lines are kept and only a line that does not fit is broken further
    /// (section 5.3). `None` means an unbreakable run is wider than the box, which no further
    /// breaking can rescue.
    fn wrap(&self, text: &str, width: quad_geom::Units) -> Option<Vec<TextLine>> {
        let line = self.measure(text);
        if line.width <= width {
            return Some(vec![line]);
        }

        let mut lines = Vec::new();
        let mut start = 0usize;
        let mut fitting: Option<usize> = None;
        for at in self.breaker.segment_str(text) {
            if at <= start {
                continue;
            }
            if self.measure(text[start..at].trim_end()).width <= width {
                fitting = Some(at);
                continue;
            }
            let cut = fitting?;
            lines.push(self.measure(text[start..cut].trim_end()));
            start = cut;
            fitting = (self.measure(text[start..at].trim_end()).width <= width).then_some(at);
        }

        let last = text[start..].trim_end();
        if !last.is_empty() {
            let measured = self.measure(last);
            if measured.width > width {
                return None;
            }
            lines.push(measured);
        }
        Some(lines)
    }

    fn measure(&self, text: &str) -> TextLine {
        let run = self.metrics.shape(text, self.theme.face_size);
        TextLine { width: to_units(&self.theme.grid, run.width), run }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quad_model::KindId;
    use quad_theme::FixedMetrics;

    fn sized(source: &str) -> Sized {
        let resolved = quad_model::resolve(&quad_syntax::parse(source).expect("parses"))
            .expect("resolves");
        measure(resolved.document, &Theme::default(), &FixedMetrics::default()).expect("measures")
    }

    const BOX: KindId = KindId(0);
    const CHOICE: KindId = KindId(1);

    #[test]
    fn a_short_label_settles_on_one_track() {
        let result = sized(r#"box a "Ship""#);
        assert_eq!(result.span_of(BOX), 1);
        assert_eq!(result.lines[0].len(), 1);
        assert_eq!(result.lines[0][0].text(), "Ship");
    }

    #[test]
    fn a_kind_is_promoted_as_one_so_every_box_of_it_stays_identical() {
        let result = sized(
            r#"
box short "Hi"
box long "Averyveryverylongunbreakablelabel"
"#,
        );
        assert_eq!(result.span_of(BOX), 2, "one long label promotes the whole kind");
    }

    #[test]
    fn the_authors_line_breaks_are_kept() {
        let result = sized(r#"box charge "Charge card" "via Stripe""#);
        let lines: Vec<&str> = result.lines[0].iter().map(|l| l.text()).collect();
        assert_eq!(lines, ["Charge card", "via Stripe"]);
    }

    #[test]
    fn a_line_that_does_not_fit_is_broken_at_a_word_boundary() {
        let result = sized(r#"box a "alpha beta gamma delta epsilon zeta eta theta iota""#);
        assert!(result.lines[0].len() > 1, "it was not broken");
        for line in &result.lines[0] {
            assert_eq!(line.text().trim(), line.text(), "no stray space survives a break");
        }
    }

    #[test]
    fn a_diamond_holds_less_text_than_a_box_of_the_same_footprint() {
        let boxed = sized(r#"box valid "Payload valid?""#);
        let diamond = sized(r#"choice valid "Payload valid?""#);
        assert!(
            diamond.span_of(CHOICE) >= boxed.span_of(BOX),
            "the inscribed rectangle of a diamond is the smaller one"
        );
    }

    #[test]
    fn a_label_that_fits_no_allowed_span_is_refused_naming_the_kind_and_the_node() {
        let resolved = quad_model::resolve(
            &quad_syntax::parse(
                r#"
kind gate choice spans [1]
gate g "An extremely long label that one diamond could not hold on any day of the week"
"#,
            )
            .expect("parses"),
        )
        .expect("resolves");
        let error = measure(resolved.document, &Theme::default(), &FixedMetrics::default())
            .expect_err("is refused");
        match &error.kind {
            ConflictKind::LabelTooLongForKind { kind, node } => {
                assert_eq!((kind.as_str(), node.as_str()), ("gate", "g"));
            }
            other => panic!("expected a label conflict, got {other:?}"),
        }
        assert_ne!(error.first, error.second, "both the kind and the node are named");
    }

    #[test]
    fn measuring_is_a_function_of_the_source_and_the_face() {
        let first = sized(r#"box a "Charge card" "via Stripe""#);
        let second = sized(r#"box a "Charge card" "via Stripe""#);
        assert_eq!(first.span_of_kind, second.span_of_kind);
        assert_eq!(first.lines, second.lines);
        assert_eq!(first.face_identity, second.face_identity);
    }

    #[test]
    fn the_measured_width_travels_onward_so_a_backend_places_what_was_measured() {
        let result = sized(r#"box a "Ship""#);
        let line = &result.lines[0][0];
        assert_eq!(line.text(), "Ship");
        assert!(line.width.get() > 0);
    }
}
