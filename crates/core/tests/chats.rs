use studyhub_core::knowledge::Scope;
use studyhub_core::Hub;
use tempfile::TempDir;

fn hub() -> (TempDir, Hub) {
    let dir = TempDir::new().unwrap();
    let hub = Hub::open(&dir.path().join("hub")).unwrap();
    (dir, hub)
}

fn about(item: &str) -> Scope {
    Scope { items: vec![item.into()], ..Default::default() }
}

#[test]
fn a_chat_keeps_every_message_in_order_and_is_named_by_the_first_question() {
    let (_d, hub) = hub();
    let chat = hub.create_chat(&Scope::default()).unwrap();
    assert_eq!(chat.title, "New chat");
    hub.add_chat_message(&chat.id, "user", "What is  entropy,\nreally?", "{}").unwrap();
    let a = hub.add_chat_message(&chat.id, "assistant", "A measure of disorder [1].", r#"{"sources":[]}"#).unwrap();
    hub.add_chat_message(&chat.id, "user", "And why does it grow?", "{}").unwrap();
    let msgs = hub.chat_messages(&chat.id).unwrap();
    assert_eq!(msgs.iter().map(|m| m.ord).collect::<Vec<_>>(), vec![0, 1, 2]);
    assert_eq!(hub.chat(&chat.id).unwrap().title, "What is entropy, really?");
    hub.update_chat_message(&a.id, "Updated [1].", "{}").unwrap();
    assert_eq!(hub.chat_messages(&chat.id).unwrap()[1].content, "Updated [1].");
    hub.rename_chat(&chat.id, "  Thermo  ").unwrap();
    assert_eq!(hub.chat(&chat.id).unwrap().title, "Thermo");
    assert!(hub.rename_chat(&chat.id, "  ").is_err());
}

#[test]
fn the_latest_chat_about_a_scope_is_found_again_and_summaries_are_kept() {
    let (_d, hub) = hub();
    let (a, b) = (about("file-a"), about("file-b"));
    let empty = hub.create_chat(&a).unwrap();
    assert!(hub.latest_chat_for(&a).unwrap().is_none(), "a chat with nothing said is not worth resuming");
    hub.add_chat_message(&empty.id, "user", "hello", "{}").unwrap();
    let newer = hub.create_chat(&a).unwrap();
    hub.add_chat_message(&newer.id, "user", "later question", "{}").unwrap();
    hub.create_chat(&b).unwrap();
    assert_eq!(hub.latest_chat_for(&a).unwrap().unwrap().id, newer.id);
    assert!(hub.latest_chat_for(&Scope::default()).unwrap().is_none());

    hub.set_chat_summary(&newer.id, "They discussed X.", 4).unwrap();
    let c = hub.chat(&newer.id).unwrap();
    assert_eq!((c.summary.as_str(), c.summary_upto), ("They discussed X.", 4));
    assert_eq!(hub.chats().unwrap().len(), 2, "the empty one is not listed");
    hub.set_chat_scope(&newer.id, &b).unwrap();
    assert_eq!(hub.chat(&newer.id).unwrap().scope.items, vec!["file-b".to_string()]);
    hub.delete_chat(&newer.id).unwrap();
    assert!(hub.chat_messages(&newer.id).unwrap().is_empty() && hub.chat(&newer.id).is_err());
}

#[test]
fn web_pages_are_kept_for_a_while_then_ignored() {
    let (_d, hub) = hub();
    assert!(hub.cached_page("https://example.com", 3600).is_none());
    hub.store_page("https://example.com", "Example", "Some text").unwrap();
    assert_eq!(hub.cached_page("https://example.com", 3600), Some(("Example".into(), "Some text".into())));
    assert!(hub.cached_page("https://example.com", -10).is_none(), "too old counts as missing");
}
