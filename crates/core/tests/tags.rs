use std::fs;
use studyhub_core::Hub;
use tempfile::TempDir;

fn hub() -> (TempDir, Hub) {
    let dir = TempDir::new().unwrap();
    let hub = Hub::open(&dir.path().join("hub")).unwrap();
    (dir, hub)
}

fn import(dir: &TempDir, hub: &Hub, folder: Option<&str>, name: &str, body: &[u8]) -> String {
    let p = dir.path().join(name);
    fs::write(&p, body).unwrap();
    hub.import_file(folder, &p).unwrap().id
}

#[test]
fn tags_are_normalised_shared_and_follow_trash() {
    let (d, hub) = hub();
    let a = import(&d, &hub, None, "a.pdf", b"%PDF-1");
    let b = import(&d, &hub, None, "b.txt", b"hello");
    assert_eq!(hub.add_tag(&a, "  #Linear   Algebra ").unwrap(), vec!["linear algebra"]);
    hub.add_tag(&a, "linear algebra").unwrap(); // same tag again changes nothing
    hub.add_tag(&b, "Linear Algebra").unwrap();
    hub.add_tag(&b, "exam").unwrap();
    assert!(hub.add_tag(&a, "   ").is_err() && hub.add_tag(&a, &"x".repeat(41)).is_err());
    let all = hub.tags().unwrap();
    assert_eq!(all.iter().map(|t| (t.name.as_str(), t.count)).collect::<Vec<_>>(), vec![("exam", 1), ("linear algebra", 2)]);
    assert_eq!(hub.items_with_tag("LINEAR ALGEBRA").unwrap().len(), 2);
    assert_eq!(hub.item_tags().unwrap()[&b], vec!["exam", "linear algebra"]);

    hub.trash_item(&b).unwrap();
    assert_eq!(hub.items_with_tag("exam").unwrap().len(), 0);
    assert!(hub.tags().unwrap().iter().all(|t| t.name != "exam"));
    hub.restore(&b).unwrap();
    assert_eq!(hub.items_with_tag("exam").unwrap().len(), 1);

    hub.remove_tag(&b, "exam").unwrap();
    assert!(hub.tags().unwrap().iter().all(|t| t.name != "exam"));
}
