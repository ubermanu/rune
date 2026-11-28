//! Searchable label runs from a laid-out Mermaid diagram, not the syntax that produced it.

use std::rc::Rc;
use rune::{Color, TextHighlight};
use super::hover::EDGE_SLOP;
use super::parts::Kind;
use super::{Scene, TITLE_GAP, measure, scenes, title_font};
use crate::{DiagramStyle, Drawing, Hover};

/// What a [`Hit`] covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitKind {
    Node,
    Edge,
    EdgeLabel,
    /// A frame's drawing: a subgraph, a lifeline, a gantt section's band.
    Frame,
    /// A frame's text: a quadrant's or an axis's name, a category under a bar, a section title.
    Label,
}

/// Where a chart plots its values: `x` runs from the left edge of `rect` to its right, `y` from
/// its bottom to its top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plot {
    /// `[x, y, w, h]` in the points of [`DrawingModel::draw`]'s element.
    pub rect: [f32; 4],
    pub x: [f64; 2],
    pub y: [f64; 2],
}

/// A place in a drawing that belongs to one node, edge or edge label, for an editor that acts
/// on what is under the pointer.
#[derive(Clone, Debug)]
pub struct Hit<'a> {
    /// The piece it belongs to: `n:A` for node `A`, `e:A>B` for the edge from `A` to `B`
    /// (`e:A>B~1` for a second one between the same two).
    pub part: &'a str,
    pub kind: HitKind,
    /// `[x, y, w, h]` in the points of [`DrawingModel::draw`]'s element, title included.
    pub rect: [f32; 4],
}

/// One prepared layout. Its title and labels can be indexed once, then drawn again with
/// different text highlights without parsing the source or laying the diagram out again.
#[derive(Clone)]
pub struct DrawingModel {
    scene: Rc<Scene>,
    style: DiagramStyle,
}

/// Prepare the same layout as [`crate::render_drawing`], retaining it for text lookup.
pub fn prepare_drawing(src: &str, style: &DiagramStyle, hover: Hover, color: Color) -> Option<DrawingModel> {
    let hover = (hover != Hover::Off).then_some((hover, color));
    Some(DrawingModel { scene: scenes::built(src, style, hover, None).0?, style: *style })
}

impl DrawingModel {
    /// `(element key, shown text)` in drawing order. Includes a displayed title, but not
    /// node IDs, source comments or the duplicate paint used to light a label on hover.
    pub fn labels(&self) -> impl Iterator<Item = (&str, &str)> {
        self.scene.title.as_deref().map(|s| ("title", s)).into_iter().chain(
            self.scene.label_keys.iter().zip(&self.scene.labels).map(|((key, _), l)| (key.as_str(), l.text.as_str()))
        )
    }

    /// Where each node, edge and edge label is drawn, nodes last so they win where they
    /// overlap an edge's place. Edges and their labels need a model prepared with hover on.
    pub fn hits(&self) -> impl Iterator<Item = Hit<'_>> {
        let s = &*self.scene;
        let k = s.scale;
        let place = self.placer();
        let edges = s.hovers.iter().filter_map(move |spot| {
            let rest = spot.key.strip_prefix("hover:e:")?;
            let (edge, tail) = rest.rsplit_once('.')?;
            let kind = if tail == "t" { HitKind::EdgeLabel } else { HitKind::Edge };
            let edge = edge.strip_suffix("|v").unwrap_or(edge);
            Some(Hit { part: &spot.key[6..6 + 2 + edge.len()], kind, rect: place(spot.rect) })
        });
        // Edges no hover spot covers (a sequence's messages): their drawing, made tall enough
        // to aim at, and their labels.
        let spotted = |part: &str| s.hovers.iter().any(|h| h.key.strip_prefix("hover:").is_some_and(|k| k.starts_with(part)));
        let slop = EDGE_SLOP / k;
        let lines = s.pieces.iter().filter(move |p| p.kind == Some(Kind::Edge) && !spotted(&p.key)).map(move |p| {
            let grow = (slop - p.size[1] / 2.0).max(0.0);
            Hit { part: p.key.as_str(), kind: HitKind::Edge, rect: place([p.at[0], p.at[1] - grow, p.size[0], p.size[1] + 2.0 * grow]) }
        });
        let labels = s.labels.iter().zip(&s.label_keys).filter_map(move |(l, (key, kind))| {
            let part = key.rsplit_once(".t")?.0;
            (*kind == Some(Kind::Edge) && !spotted(part))
                .then(|| Hit { part, kind: HitKind::EdgeLabel, rect: place([l.at[0] - 1.0, l.at[1], l.size[0] + 2.0, l.size[1]]) })
        });
        let nodes = s.pieces.iter().filter(|p| p.kind == Some(Kind::Node)).map(move |p| Hit {
            part: p.key.as_str(),
            kind: HitKind::Node,
            rect: place([p.at[0], p.at[1], p.size[0], p.size[1]]),
        });
        let frames = s.pieces.iter().filter(|p| p.kind == Some(Kind::Frame)).map(move |p| Hit {
            part: p.key.as_str(),
            kind: HitKind::Frame,
            rect: place([p.at[0], p.at[1], p.size[0], p.size[1]]),
        });
        let names = s.labels.iter().zip(&s.label_keys).filter_map(move |(l, (key, kind))| {
            let part = key.rsplit_once(".t")?.0;
            (*kind == Some(Kind::Frame)).then(|| Hit { part, kind: HitKind::Label, rect: place([l.at[0] - 1.0, l.at[1], l.size[0] + 2.0, l.size[1]]) })
        });
        frames.chain(edges).chain(lines).chain(labels).chain(names).chain(nodes)
    }

    /// Where a chart plots its values, for an editor that turns a drag into a value.
    pub fn plot(&self) -> Option<Plot> {
        let (r, x, y) = self.scene.plot?;
        Some(Plot { rect: self.placer()(r), x, y })
    }

    /// Moves a rectangle in the scene's full points to where [`Self::draw`]'s element shows it.
    fn placer(&self) -> impl Fn([f32; 4]) -> [f32; 4] + Copy + use<> {
        let s = &*self.scene;
        let k = s.scale;
        let (ox, oy) = match s.title.as_deref() {
            Some(title) => {
                let t = measure(title, title_font(&self.style)).size;
                let w = s.size[0].max(t[0] + 2.0);
                ((w - s.size[0]) / 2.0, t[1] + TITLE_GAP)
            }
            None => (0.0, 0.0),
        };
        move |r: [f32; 4]| [ox + r[0] * k, oy + r[1] * k, r[2] * k, r[3] * k]
    }

    /// Whether text ranges for `other` still describe this exact layout.
    pub fn same_layout(&self, other: &Self) -> bool { Rc::ptr_eq(&self.scene, &other.scene) }

    /// Draw with UTF-8 byte ranges local to each label. Keys are the ones returned by
    /// [`Self::labels`]. A hover copy uses the same marks as the label underneath it.
    pub fn draw(&self, marks: impl Fn(&str) -> Vec<TextHighlight>) -> Drawing {
        let (el, size) = self.scene.drawing(&self.style, Some(&marks));
        Drawing { el, size, surface: self.style.surface, surface_border: self.style.surface_border }
    }
}

#[cfg(test)]
#[path = "drawing_tests.rs"]
mod tests;
