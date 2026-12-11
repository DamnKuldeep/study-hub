use std::fs;
use studyhub_core::Hub;
use tempfile::TempDir;

fn hub_with_pdf() -> (TempDir, Hub, String) {
    let dir = TempDir::new().unwrap();
    let hub = Hub::open(&dir.path().join("hub")).unwrap();
    let src = dir.path().join("paper.pdf");
    fs::write(&src, b"%PDF-1.4 test").unwrap();
    let item = hub.import_file(None, &src).unwrap();
    (dir, hub, item.id)
}

#[test]
fn marks_are_validated_commented_and_ordered_by_page() {
    let (_d, hub, id) = hub_with_pdf();
    let hl = r##"{"rects":[[0.1,0.2,0.3,0.02]],"text":"entropy"}"##;
    let ink = r#"{"points":[[0.1,0.1],[0.2,0.2]],"width":0.004}"#;

    let late = hub.add_annotation(&id, 5, "highlight", "#ffd54a", hl).unwrap();
    let early = hub.add_annotation(&id, 2, "ink", "#e53935", ink).unwrap();
    let ids: Vec<_> = hub.annotations(&id).unwrap().into_iter().map(|a| a.id).collect();
    assert_eq!(ids, vec![early.id.clone(), late.id.clone()]);

    // Bad input is refused.
    assert!(hub.add_annotation(&id, 0, "highlight", "#ffd54a", hl).is_err());
    assert!(hub.add_annotation(&id, 1, "stamp", "#ffd54a", hl).is_err());
    assert!(hub.add_annotation(&id, 1, "highlight", "yellow", hl).is_err());
    assert!(hub.add_annotation(&id, 1, "highlight", "#ffd54a", "not json").is_err());
    assert!(hub.add_annotation("missing", 1, "highlight", "#ffd54a", hl).is_err());

    // Comments set, trim and clear.
    assert_eq!(hub.set_annotation_comment(&late.id, "  key idea ").unwrap().comment.as_deref(), Some("key idea"));
    assert_eq!(hub.set_annotation_comment(&late.id, "   ").unwrap().comment, None);
    assert_eq!(hub.set_annotation_color(&late.id, "#43a047").unwrap().color, "#43a047");

    hub.delete_annotation(&early.id).unwrap();
    assert_eq!(hub.annotations(&id).unwrap().len(), 1);
}

#[test]
fn marks_go_with_their_document() {
    let (_d, hub, id) = hub_with_pdf();
    hub.add_annotation(&id, 1, "highlight", "#ffd54a", r#"{"rects":[]}"#).unwrap();
    hub.trash_item(&id).unwrap();
    hub.empty_trash().unwrap();
    assert!(hub.annotations(&id).unwrap().is_empty());
}

#[test]
fn only_you_change_a_pdfs_status() {
    let (_d, hub, id) = hub_with_pdf();
    assert_eq!(hub.item(&id).unwrap().status, "new");
    // Scrolling through, even to the last page, leaves the status alone.
    for page in [1, 4, 10] {
        assert_eq!(hub.save_progress(&id, page, Some(10)).unwrap().status, "new");
    }
    assert_eq!(hub.item(&id).unwrap().progress, 10);
    // Adding a note says you're reading it.
    hub.add_note(&id, Some("p:2"), "key idea").unwrap();
    assert_eq!(hub.item(&id).unwrap().status, "reading");
    // You decide the rest, and neither notes nor scrolling undo it.
    hub.set_status(&id, "new").unwrap();
    assert_eq!(hub.save_progress(&id, 3, Some(10)).unwrap().status, "new");
    hub.set_status(&id, "done").unwrap();
    hub.add_note(&id, None, "another").unwrap();
    assert_eq!(hub.item(&id).unwrap().status, "done");
}

#[test]
fn text_marks_can_be_edited() {
    let (_d, hub, id) = hub_with_pdf();
    let t = hub.add_annotation(&id, 1, "text", "#e53935", r#"{"x":0.1,"y":0.1,"w":0.2,"h":0.05,"size":0.02,"text":"hi"}"#).unwrap();
    let t = hub.set_annotation_data(&t.id, r#"{"x":0.1,"y":0.1,"w":0.2,"h":0.05,"size":0.02,"text":"hello"}"#).unwrap();
    assert!(t.data.contains("hello"));
    assert!(hub.set_annotation_data(&t.id, "nope").is_err());
}

#[test]
fn you_choose_how_far_you_have_read() {
    let (_d, hub, id) = hub_with_pdf();
    hub.save_progress(&id, 3, Some(40)).unwrap(); // knows the page count now
    assert_eq!(hub.item(&id).unwrap().read_to, 0);
    let it = hub.set_read_to(&id, 12).unwrap();
    assert_eq!((it.read_to, it.status.as_str()), (12, "reading"));
    // Scrolling around doesn't change it, and it never completes the item.
    hub.save_progress(&id, 40, Some(40)).unwrap();
    assert_eq!(hub.item(&id).unwrap().read_to, 12);
    assert_eq!(hub.set_read_to(&id, 40).unwrap().status, "reading");
    assert!(hub.set_read_to(&id, 41).is_err());
    assert!(hub.set_read_to(&id, -1).is_err());
    assert_eq!(hub.set_read_to(&id, 0).unwrap().read_to, 0);
}
