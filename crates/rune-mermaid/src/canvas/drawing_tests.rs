use crate::{DiagramStyle, Hover, HitKind, prepare_drawing};

fn hits(src: &str) -> Vec<(String, HitKind, [f32; 4])> {
    let style = DiagramStyle::neutral(false);
    let model = prepare_drawing(src, &style, Hover::Edges, style.text).unwrap();
    model.hits().map(|h| (h.part.to_owned(), h.kind, h.rect)).collect()
}

fn rect(hits: &[(String, HitKind, [f32; 4])], part: &str, kind: HitKind) -> [f32; 4] {
    hits.iter().find(|h| h.0 == part && h.1 == kind).unwrap_or_else(|| panic!("no {part} {kind:?} in {hits:?}")).2
}

#[test]
fn every_node_edge_and_edge_label_has_a_place() {
    let h = hits("flowchart LR\n  A[Open] -->|then| B[Parse]\n  C[Alone]");
    let (a, b) = (rect(&h, "n:A", HitKind::Node), rect(&h, "n:B", HitKind::Node));
    rect(&h, "n:C", HitKind::Node);
    assert!(a[0] + a[2] <= b[0], "A sits left of B: {a:?} {b:?}");
    let edge = rect(&h, "e:A>B", HitKind::Edge);
    assert!(edge[0] < b[0] && edge[0] + edge[2] > a[0] + a[2], "the edge spans the gap: {edge:?}");
    rect(&h, "e:A>B", HitKind::EdgeLabel);
}

#[test]
fn places_sit_below_the_title() {
    let plain = hits("flowchart LR\n  A --> B");
    let titled = hits("---\ntitle: Load\n---\nflowchart LR\n  A --> B");
    let (p, t) = (rect(&plain, "n:A", HitKind::Node), rect(&titled, "n:A", HitKind::Node));
    assert!(t[1] > p[1] + 10.0, "{p:?} {t:?}");
}

#[test]
fn nodes_come_last_so_they_win_under_the_pointer() {
    let h = hits("flowchart TD\n  A --> B");
    let last_edge = h.iter().rposition(|x| x.1 != HitKind::Node).unwrap();
    let first_node = h.iter().position(|x| x.1 == HitKind::Node).unwrap();
    assert!(last_edge < first_node);
}

#[test]
fn sequence_messages_and_their_labels_have_places() {
    let h = hits("sequenceDiagram\n  participant A\n  participant B\n  A->>B: hello\n  B-->>A: back");
    let (a, b) = (rect(&h, "n:p0", HitKind::Node), rect(&h, "n:p1", HitKind::Node));
    rect(&h, "n:p0.end", HitKind::Node);
    let first = rect(&h, "e:m0", HitKind::Edge);
    let second = rect(&h, "e:m1", HitKind::Edge);
    assert!(first[1] < second[1], "messages run down: {first:?} {second:?}");
    assert!(first[3] >= 16.0, "a line is thick enough to aim at: {first:?}");
    assert!(first[0] <= a[0] + a[2] && first[0] + first[2] >= b[0], "{first:?}");
    let label = rect(&h, "e:m0", HitKind::EdgeLabel);
    assert!(label[1] < first[1] + first[3]);
}

fn model(src: &str) -> crate::DrawingModel {
    let style = DiagramStyle::neutral(false);
    prepare_drawing(src, &style, Hover::Off, style.text).unwrap()
}

#[test]
fn quadrant_points_corners_and_axes_have_places_and_a_plot() {
    let src = "quadrantChart\n  x-axis Low --> High\n  y-axis Bottom --> Top\n  quadrant-1 Big\n  quadrant-2 Quick\n  quadrant-3 Fill\n  quadrant-4 Sink\n  Math: [0.75, 0.25]";
    let h = hits(src);
    let p = rect(&h, "n:pt0", HitKind::Node);
    for part in ["g:q1", "g:q2", "g:q3", "g:q4", "g:x0", "g:x1", "g:y0", "g:y1"] {
        rect(&h, part, HitKind::Label);
    }
    let plot = model(src).plot().unwrap();
    assert_eq!((plot.x, plot.y), ([0.0, 1.0], [0.0, 1.0]));
    let cx = plot.rect[0] + plot.rect[2] * 0.75;
    let cy = plot.rect[1] + plot.rect[3] * 0.75;
    assert!(contains(p, [cx, cy]), "the point sits at its value: {p:?} {plot:?}");
}

#[test]
fn bars_and_categories_have_places_and_a_plot() {
    let src = "xychart-beta\n  x-axis [Sep, Oct]\n  y-axis 0 --> 30\n  bar [10, 20]";
    let h = hits(src);
    let (a, b) = (rect(&h, "n:bar0.0", HitKind::Node), rect(&h, "n:bar0.1", HitKind::Node));
    assert!(b[3] > a[3] * 1.8, "the second bar is twice as tall: {a:?} {b:?}");
    rect(&h, "g:cat0", HitKind::Label);
    rect(&h, "g:cat1", HitKind::Label);
    let plot = model(src).plot().unwrap();
    assert_eq!((plot.x, plot.y), ([0.0, 2.0], [0.0, 30.0]));
    let top = plot.rect[1] + plot.rect[3] * (1.0 - 20.0 / 30.0);
    assert!((b[1] - top).abs() < 1.5, "{b:?} {plot:?}");
}

#[test]
fn tasks_sections_and_milestones_have_places_and_a_plot() {
    let src = "gantt\n  dateFormat YYYY-MM-DD\n  section Core\n    Model :2027-01-04, 2027-01-11\n  section Docs\n    Guide :2027-01-11, 2027-01-18\n    v1 :milestone, 2027-01-18, 0d";
    let h = hits(src);
    let (model_bar, guide) = (rect(&h, "n:task0", HitKind::Node), rect(&h, "n:task1", HitKind::Node));
    rect(&h, "n:task2", HitKind::Node);
    rect(&h, "g:sec0", HitKind::Frame);
    rect(&h, "g:sec1", HitKind::Label);
    let plot = model(src).plot().unwrap();
    let day = 86_400_000.0;
    let start = 20_822.0 * day;
    assert_eq!(plot.x[0], start, "2027-01-04");
    let x = |t: f64| plot.rect[0] + ((t - plot.x[0]) / (plot.x[1] - plot.x[0])) as f32 * plot.rect[2];
    assert!((model_bar[0] - x(start)).abs() < 2.0, "{model_bar:?} {plot:?}");
    assert!((guide[0] - x(start + 7.0 * day)).abs() < 2.0, "{guide:?}");
    assert_eq!(plot.y, [3.0, 0.0], "rows count down the plot");
}

fn contains(r: [f32; 4], p: [f32; 2]) -> bool {
    (r[0]..=r[0] + r[2]).contains(&p[0]) && (r[1]..=r[1] + r[3]).contains(&p[1])
}
