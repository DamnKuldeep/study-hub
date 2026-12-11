use std::fs;
use studyhub_core::knowledge::Scope;
use studyhub_core::Hub;
use tempfile::TempDir;

fn hub() -> (TempDir, Hub) {
    let dir = TempDir::new().unwrap();
    let hub = Hub::open(&dir.path().join("hub")).unwrap();
    (dir, hub)
}

fn import(dir: &TempDir, hub: &Hub, name: &str, body: &str) -> String {
    let p = dir.path().join(name);
    fs::write(&p, body).unwrap();
    hub.import_file(None, &p).unwrap().id
}

fn unit(v: &[f32]) -> Vec<f32> {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    v.iter().map(|x| x / n).collect()
}

const M: &str = "test-model";

#[test]
fn files_become_passages_that_are_found_by_keyword_and_follow_the_trash() {
    let (d, hub) = hub();
    let a = import(&d, &hub, "heat.txt", "Entropy measures disorder. The second law says entropy of an isolated system never decreases.");
    let b = import(&d, &hub, "cells.txt", "Mitochondria produce ATP through oxidative phosphorylation.");
    assert_eq!(hub.knowledge_stats(M).unwrap().items, 2);

    let hits = hub.retrieve("What does the second law say about entropy?", None, &Scope::default(), 5).unwrap();
    assert_eq!(hits[0].item_id, a);
    assert_eq!(hits[0].item_title, "heat");
    assert!(hits[0].keyword && hits[0].anchor.starts_with("l:"));
    assert!(hits.iter().all(|h| h.item_id != b));

    hub.trash_item(&a).unwrap();
    assert!(hub.retrieve("entropy", None, &Scope::default(), 5).unwrap().is_empty());
    assert_eq!(hub.knowledge_stats(M).unwrap().chunks, 1);
    let batch = hub.trash_list().unwrap()[0].id.clone();
    hub.restore(&batch).unwrap();
    assert_eq!(hub.retrieve("entropy", None, &Scope::default(), 5).unwrap().len(), 1);
}

#[test]
fn scope_limits_what_can_be_read() {
    let (d, hub) = hub();
    let physics = hub.create_folder(None, "Physics", None).unwrap();
    let a = import(&d, &hub, "a.txt", "Photons carry energy proportional to frequency.");
    let b = import(&d, &hub, "b.txt", "Energy is conserved in every closed system.");
    hub.move_item(&a, Some(&physics.id)).unwrap();
    hub.add_tag(&b, "revision").unwrap();

    let all = hub.retrieve("energy", None, &Scope::default(), 5).unwrap();
    assert_eq!(all.len(), 2);
    let in_folder = hub.retrieve("energy", None, &Scope { folders: vec![physics.id.clone()], ..Default::default() }, 5).unwrap();
    assert_eq!(in_folder.iter().map(|h| h.item_id.as_str()).collect::<Vec<_>>(), vec![a.as_str()]);
    let tagged = hub.retrieve("energy", None, &Scope { tags: vec!["#Revision".into()], ..Default::default() }, 5).unwrap();
    assert_eq!(tagged.iter().map(|h| h.item_id.as_str()).collect::<Vec<_>>(), vec![b.as_str()]);
    let one = hub.retrieve("energy", None, &Scope { items: vec![b.clone()], ..Default::default() }, 5).unwrap();
    assert_eq!(one.len(), 1);
    let unsorted = hub.retrieve("energy", None, &Scope { folders: vec!["unsorted".into()], ..Default::default() }, 5).unwrap();
    assert_eq!(unsorted[0].item_id, b);
}

#[test]
fn meaning_search_finds_passages_that_share_no_words_and_other_models_are_ignored() {
    let (d, hub) = hub();
    let a = import(&d, &hub, "a.txt", "The cat sat on the mat.");
    let b = import(&d, &hub, "b.txt", "Quarterly revenue grew by nine percent.");
    let pending = hub.pending_passages(M, 10).unwrap();
    assert_eq!(pending.len(), 2);
    // Fake vectors: the cat passage points along x, the revenue passage along y.
    let vecs: Vec<(i64, Vec<f32>)> = pending.iter().map(|(id, t)| (*id, if t.contains("cat") { vec![3.0, 0.1] } else { vec![0.1, 3.0] })).collect();
    hub.save_vectors(M, &vecs).unwrap();
    assert!(hub.pending_passages(M, 10).unwrap().is_empty());
    assert_eq!(hub.knowledge_stats(M).unwrap().embedded, 2);

    let q = unit(&[1.0, 0.0]);
    let hits = hub.retrieve("kitten feline", Some((M, &q)), &Scope::default(), 2).unwrap();
    assert_eq!(hits[0].item_id, a);
    assert!(hits[0].similarity.unwrap() > 0.9 && !hits[0].keyword);
    assert!(hits[0].similarity.unwrap() > hits[1].similarity.unwrap());
    assert_eq!(hits[1].item_id, b);
    // A query from a different model never matches these vectors.
    assert!(hub.retrieve("zzzz", Some(("other", &q)), &Scope::default(), 2).unwrap().is_empty());
    // Switching model: old vectors are dropped and everything is pending again.
    hub.drop_other_vectors("other").unwrap();
    assert_eq!(hub.pending_passages("other", 10).unwrap().len(), 2);
}

#[test]
fn reindexing_unchanged_text_does_nothing_and_changed_text_replaces_passages() {
    let (d, hub) = hub();
    let id = import(&d, &hub, "n.txt", "alpha beta gamma");
    let pages = [(1, "alpha beta gamma".to_string())];
    hub.index_pages(&id, &pages).unwrap();
    let before = hub.pending_passages(M, 10).unwrap();
    assert_eq!(before.len(), 1);
    hub.save_vectors(M, &[(before[0].0, vec![1.0, 0.0])]).unwrap();
    hub.index_pages(&id, &pages).unwrap();
    assert!(hub.pending_passages(M, 10).unwrap().is_empty(), "the vector survives an unchanged re-index");

    hub.index_pages(&id, &[(1, "completely different words".into()), (2, "on page two".into())]).unwrap();
    assert_eq!(hub.pending_passages(M, 10).unwrap().len(), 1, "old passage gone; the two tiny pages became one passage needing a vector");
    let hits = hub.retrieve("different", None, &Scope::default(), 5).unwrap();
    assert_eq!(hits[0].anchor, "p:1");
    assert!(hub.retrieve("alpha", None, &Scope::default(), 5).unwrap().is_empty());
}

#[test]
fn a_long_file_is_cut_and_neighbours_can_be_read_in_order() {
    let (d, hub) = hub();
    let long = (0..300).map(|i| format!("Sentence number {i} talks about topic {} in detail.", i % 7)).collect::<Vec<_>>().join(" ");
    import(&d, &hub, "long.txt", &long);
    let s = hub.knowledge_stats(M).unwrap();
    assert!(s.chunks > 5, "{s:?}");
    let hits = hub.retrieve("Sentence number 150", None, &Scope::default(), 3).unwrap();
    assert!(!hits.is_empty());
    let around = hub.passage_neighbours(&hits[0], 1).unwrap();
    assert!(around.len() <= 2 && around.iter().all(|p| (p.ord - hits[0].ord).abs() == 1));
}

#[test]
fn a_whole_file_can_be_sampled_evenly_in_reading_order() {
    let (d, hub) = hub();
    let long = (0..300).map(|i| format!("Sentence number {i} talks about topic {} in detail.", i % 7)).collect::<Vec<_>>().join(" ");
    let id = import(&d, &hub, "long.txt", &long);
    let total = hub.knowledge_stats(M).unwrap().chunks as usize;
    let picks = hub.spread_passages(&id, 4).unwrap();
    assert_eq!(picks.len(), 4);
    assert!(picks.windows(2).all(|w| w[0].ord < w[1].ord));
    assert_eq!((picks[0].ord, picks[3].ord), (0, total as i64 - 1), "starts at the beginning and ends at the end");
    assert_eq!(hub.spread_passages(&id, 1000).unwrap().len(), total);
}

#[test]
fn a_playlist_stands_for_its_videos_and_a_scope_can_be_measured_and_sampled() {
    use studyhub_core::library::playlists::{NewPlaylist, NewVideo};
    let (d, hub) = hub();
    let pl = hub.add_playlist(None, &NewPlaylist {
        external_id: "PL1".into(),
        title: "Course".into(),
        url: "https://youtube.com/playlist?list=PL1".into(),
        videos: vec![
            NewVideo { external_id: "v1".into(), title: "Lecture one".into(), duration: 60 },
            NewVideo { external_id: "v2".into(), title: "Lecture two".into(), duration: 60 },
        ],
    }).unwrap();
    let videos = hub.playlist_videos(&pl.id).unwrap();
    hub.index_pages(&videos[0].id, &[(1, "Lecture one covers vectors and matrices.".into())]).unwrap();
    hub.index_pages(&videos[1].id, &[(1, "Lecture two covers eigenvalues.".into())]).unwrap();
    let other = import(&d, &hub, "other.txt", "Unrelated cooking notes about vectors of flavour.");

    let scope = Scope { items: vec![pl.id.clone()], ..Default::default() };
    assert_eq!(hub.scope_info(&scope).unwrap().items, 2);
    assert_eq!(hub.retrieve("vectors", None, &scope, 5).unwrap().len(), 1, "only the playlist's videos");
    assert_eq!(hub.scope_info(&Scope::default()).unwrap().items, 3);
    let one = Scope { items: vec![videos[1].id.clone()], ..Default::default() };
    assert_eq!(hub.scope_info(&one).unwrap().passages, 1);
    assert_eq!(hub.sample_passages(&Scope::default(), 2).unwrap().len(), 2);
    assert!(hub.sample_passages(&Scope { items: vec![other], ..Default::default() }, 9).unwrap().len() == 1);
}

#[test]
fn a_transcript_is_stored_windowed_searchable_and_removable() {
    use studyhub_core::library::playlists::{NewPlaylist, NewVideo};
    use studyhub_core::library::transcripts::Segment;
    let (_d, hub) = hub();
    let pl = hub.add_playlist(None, &NewPlaylist {
        external_id: "PL2".into(), title: "Physics".into(), url: "https://youtube.com/playlist?list=PL2".into(),
        videos: vec![NewVideo { external_id: "a1".into(), title: "Entropy".into(), duration: 600 }, NewVideo { external_id: "a2".into(), title: "Waves".into(), duration: 600 }],
    }).unwrap();
    let vids = hub.playlist_videos(&pl.id).unwrap();
    let scope = Scope { items: vec![pl.id.clone()], ..Default::default() };
    let status = hub.media_in(&scope).unwrap();
    assert_eq!(status.len(), 2);
    assert!(status.iter().all(|m| m.source.is_none()), "nothing transcribed yet");
    assert!(hub.scope_info(&scope).unwrap().passages == 0, "a video with no transcript has nothing to read");

    let seg = |s: f64, t: &str| Segment { start: s, text: t.into() };
    let pad = " This part of the lecture goes on for a good while so that it makes a passage of its own.";
    let segments = vec![seg(0.0, &format!("Welcome to the lecture.{pad}")), seg(4.0, "Today: entropy."), seg(70.0, &format!("The second law says disorder grows.{pad}")), seg(75.5, ""), seg(130.0, &format!("Questions?{pad}"))];
    hub.save_transcript(&vids[0].id, "captions", "en", &segments).unwrap();

    let t = hub.transcript(&vids[0].id).unwrap().unwrap();
    assert_eq!((t.source.as_str(), t.segments.len()), ("captions", 5));
    let hits = hub.retrieve("second law disorder", None, &scope, 3).unwrap();
    assert_eq!(hits[0].item_id, vids[0].id);
    assert_eq!(hits[0].anchor, "t:70", "the passage knows the second it starts at");
    assert_eq!(hub.scope_info(&scope).unwrap().items, 1);
    assert_eq!(hub.media_in(&scope).unwrap().iter().filter(|m| m.source.is_some()).count(), 1);
    // spoken words are found by the ordinary search too
    assert!(hub.search("disorder", 5, &Default::default()).unwrap().iter().any(|h| h.kind == "doc" && h.anchor.as_deref() == Some("t:70")));

    hub.save_transcript(&vids[0].id, "speech", "en", &[seg(0.0, "Replaced entirely.")]).unwrap();
    assert!(hub.retrieve("disorder", None, &scope, 3).unwrap().is_empty());
    assert!(hub.save_transcript(&vids[1].id, "captions", "en", &[seg(0.0, "  ")]).is_err());
    hub.delete_transcript(&vids[0].id).unwrap();
    assert!(hub.transcript(&vids[0].id).unwrap().is_none());
    assert_eq!(hub.scope_info(&scope).unwrap().passages, 0);
}

#[test]
fn transcript_lines_are_grouped_into_timed_windows() {
    use studyhub_core::library::transcripts::{blocks, Segment};
    let segs: Vec<Segment> = (0..40).map(|i| Segment { start: i as f64 * 5.0, text: format!("line {i}") }).collect();
    let b = blocks(&segs);
    assert_eq!(b[0].0, "t:0");
    assert_eq!(b[1].0, "t:45", "a new window every 45 seconds");
    assert!(b.windows(2).all(|w| w[0].0 != w[1].0));
    assert!(b[0].1.starts_with("line 0 line 1"));
}

#[test]
fn the_files_of_a_scope_are_listed_and_a_file_can_be_read_from_a_position() {
    let (d, hub) = hub();
    let mut body = String::new();
    for i in 1..=120 {
        body.push_str(&format!("line number {i} of the long file\n"));
    }
    let big = import(&d, &hub, "big.txt", &body);
    let small = import(&d, &hub, "small.txt", "short");
    let (items, total) = hub.scope_items(&Scope::default(), 10).unwrap();
    assert_eq!((items.len(), total), (2, 2));
    assert!(items.iter().any(|i| i.id == big && i.passages >= 3) && items.iter().any(|i| i.id == small && i.passages == 1));
    let (only, total) = hub.scope_items(&Scope { items: vec![small.clone()], ..Default::default() }, 10).unwrap();
    assert_eq!((only.len(), total), (1, 1));
    let from = hub.passages_from(&big, "l:41", 2).unwrap();
    assert_eq!(from.len(), 2);
    assert_eq!(from[0].anchor, "l:41");
    assert!(from[0].ord + 1 == from[1].ord);
    assert_eq!(hub.passages_from(&big, "start", 1).unwrap()[0].anchor, "l:1");
    assert_eq!(hub.passages_from(&big, "p:9", 1).unwrap()[0].anchor, "l:1", "a position of another kind starts at the top");
}
