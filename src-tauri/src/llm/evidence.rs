//! What the agent has found so far: passages from files and web pages, each with a short tag (P1, P2…) the agent
//! can refer to, and a weight saying how much it seems to matter. At the end the best ones that fit are chosen.

use super::prompt;
use studyhub_core::knowledge::Passage;

struct Entry {
    p: Passage,
    weight: f32,
}

#[derive(Default)]
pub struct Evidence {
    list: Vec<Entry>,
}

fn same(a: &Passage, b: &Passage) -> bool {
    if a.id != 0 && b.id != 0 {
        return a.id == b.id;
    }
    a.item_id == b.item_id && a.anchor == b.anchor && a.text.chars().take(80).eq(b.text.chars().take(80))
}

impl Evidence {
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Add passages from a search, best first. Passages already held only gain weight. Returns the tags of the new ones.
    pub fn add(&mut self, passages: Vec<Passage>, base_weight: f32) -> Vec<String> {
        let mut fresh = Vec::new();
        for (rank, p) in passages.into_iter().enumerate() {
            let w = base_weight / (4.0 + rank as f32);
            match self.list.iter_mut().position(|e| same(&e.p, &p)) {
                Some(i) => self.list[i].weight += w,
                None => {
                    self.list.push(Entry { p, weight: w });
                    fresh.push(format!("P{}", self.list.len()));
                }
            }
        }
        fresh
    }

    /// True when every one of these passages is already held.
    pub fn knows_all(&self, passages: &[Passage]) -> bool {
        passages.iter().all(|p| self.list.iter().any(|e| same(&e.p, p)))
    }

    pub fn get(&self, tag: &str) -> Option<&Passage> {
        let n: usize = tag.trim().trim_start_matches(['P', 'p']).parse().ok()?;
        self.list.get(n.checked_sub(1)?).map(|e| &e.p)
    }

    /// One line per passage for the planner: tag, where it is from, and how it begins.
    pub fn brief(&self, from: usize, chars: usize) -> Vec<String> {
        self.list.iter().enumerate().skip(from).map(|(i, e)| {
            let at = prompt::place(&e.p.anchor);
            let head: String = e.p.text.chars().take(chars).collect();
            format!("P{} [{}{}{}] {}", i + 1, e.p.item_title, if at.is_empty() { "" } else { ", " }, at, head.replace('\n', " "))
        }).collect()
    }

    /// The passages that fit in `budget` tokens, best first by weight, returned in reading order (each file top to bottom,
    /// files in order of their best passage) so the answer reads them as the author laid them out.
    pub fn select(&self, budget: usize) -> Vec<Passage> {
        let mut ranked: Vec<&Entry> = self.list.iter().collect();
        ranked.sort_by(|a, b| b.weight.total_cmp(&a.weight));
        prompt::fit_in_order(ranked.into_iter().map(|e| e.p.clone()).collect(), budget)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(id: i64, item: &str, anchor: &str, text: &str) -> Passage {
        Passage { id, item_id: item.into(), item_title: format!("Title {item}"), item_kind: "pdf".into(), anchor: anchor.into(), ord: anchor[2..].parse().unwrap_or(0), text: text.into(), similarity: None, keyword: true }
    }

    #[test]
    fn passages_get_tags_duplicates_only_add_weight_and_tags_resolve() {
        let mut e = Evidence::default();
        let tags = e.add(vec![p(1, "a", "p:1", "first"), p(2, "a", "p:2", "second")], 1.0);
        assert_eq!(tags, vec!["P1", "P2"]);
        assert!(e.add(vec![p(2, "a", "p:2", "second"), p(3, "b", "p:9", "third")], 1.0) == vec!["P3"]);
        assert_eq!(e.len(), 3);
        assert_eq!(e.get("P3").unwrap().text, "third");
        assert_eq!(e.get(" p1 ").unwrap().text, "first");
        assert!(e.get("P9").is_none() && e.get("P0").is_none() && e.get("x").is_none());
    }

    #[test]
    fn web_passages_without_ids_are_told_apart_by_address_and_place() {
        let mut e = Evidence::default();
        let w = |a: &str, t: &str| Passage { id: 0, item_id: "https://x.test".into(), item_title: "X".into(), item_kind: "web".into(), anchor: a.into(), ord: 0, text: t.into(), similarity: None, keyword: true };
        assert_eq!(e.add(vec![w("w:0", "one"), w("w:1", "two")], 1.0).len(), 2);
        assert!(e.add(vec![w("w:0", "one")], 1.0).is_empty());
    }

    #[test]
    fn the_heaviest_fit_and_come_back_in_reading_order() {
        let mut e = Evidence::default();
        let long = "word ".repeat(60);
        e.add(vec![p(1, "a", "p:5", &long)], 0.2);
        e.add(vec![p(2, "b", "p:1", &long)], 1.0);
        e.add(vec![p(3, "a", "p:2", &long)], 0.9);
        let all = e.select(10_000);
        assert_eq!(all.iter().map(|x| x.id).collect::<Vec<_>>(), vec![2, 3, 1], "file b holds the heaviest, then a top to bottom");
        let tight = e.select(250); // room for two
        assert_eq!(tight.iter().map(|x| x.id).collect::<Vec<_>>(), vec![2, 3], "the lightest is left out");
        assert!(e.brief(0, 20)[0].starts_with("P1 [Title a, page 5] word word"));
    }
}

#[cfg(test)]
mod knows_tests {
    use super::*;

    fn p(id: i64) -> Passage {
        Passage { id, item_id: "i".into(), item_title: "t".into(), item_kind: "pdf".into(), anchor: format!("p:{id}"), ord: id, text: format!("text {id}"), similarity: None, keyword: true }
    }

    #[test]
    fn only_passages_already_held_count_as_known() {
        let mut ev = Evidence::default();
        ev.add(vec![p(1), p(2)], 1.0);
        assert!(ev.knows_all(&[p(1), p(2)]));
        assert!(!ev.knows_all(&[p(1), p(3)]));
    }
}
