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
