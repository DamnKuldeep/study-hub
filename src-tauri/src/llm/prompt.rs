//! Building what the model reads: how much of each kind of text fits, how conversation history is
//! kept short, and checking the citations in an answer. Pure functions, so they can be tested.

use super::client::Message;
use studyhub_core::knowledge::Passage;

/// Characters per token. Lower than the usual ~4 so estimates err on the safe side.
const CHARS_PER_TOKEN: f32 = 3.0;
const VERBATIM_MESSAGES: usize = 6;
/// Tokens kept free for the tutor instructions, the question and the labels around the sources.
const OVERHEAD: usize = 2000;
/// Older answers are kept to about this many characters when they are sent again.
const OLD_ANSWER_CHARS: usize = 1200;

pub fn tokens(text: &str) -> usize {
    (text.chars().count() as f32 / CHARS_PER_TOKEN).ceil() as usize
}

/// How a model's window is divided.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Budget {
    pub window: usize,
    pub history: usize,
    pub passages: usize,
    pub answer: usize,
}

impl Budget {
    pub fn new(window: usize) -> Self {
        // Room is kept for the instructions, the question and the framing around the sources.
        let usable = window.saturating_sub(OVERHEAD);
        Self { window, history: usable * 15 / 100, passages: usable * 50 / 100, answer: usable * 25 / 100 }
    }
}

/// How the final answer is written: a tutor who explains, grounded in the sources, in clean Markdown with LaTeX math.
pub const TUTOR: &str = "You are a patient, expert tutor helping a student learn from their own material. You have already looked things up; the numbered sources below are what you found.

GROUNDING
- Every source below begins with where it came from: \"From your file ...\" is the student's own material; \"From the web ...\" is a public web page the student did not write and may never have seen. They are your evidence. Treat them as notes you have read, not as something to cite.
- Keep the two apart in your answer. Say \"your notes\", \"your file\" or \"the lecture\" only for \"From your file\" sources. For \"From the web\" sources say \"a web page\" or name the site (\"According to Wikipedia...\", \"The EMA page says...\"). Never describe web content as being in the student's sources, notes or files, and never say their files contain something that only a web page showed.
- Do NOT write citation numbers, footnotes, \"[1]\" markers or a list of sources. When it helps the student, say where something comes from in plain words: \"Your notes say...\", \"In the lecture...\", \"According to Wikipedia...\".
- Use your own knowledge freely to explain: intuition, examples, analogies, derivations, corrections, background. When you go beyond the sources, say so briefly (for example \"Beyond your notes:\").
- If sources disagree or look wrong, say so. If they do not cover the question, say what is missing, then answer from your own knowledge and label it.
- Never invent quotes, page numbers, or facts attributed to a source. Never mention sources you did not use. Do not mention source numbers or call them \"Source 3\"; refer to a video as \"the lecture\" or \"the video\" and a document by its name or as \"your notes\".
- Do not bring in details of a different tool or library and present them as part of the student's material (for example PyTorch settings when the material is a from-scratch implementation). If you add something from outside, say it is from outside.

TEACHING
- Do not just repeat the sources. Explain: lead with the direct answer in one or two sentences, then the idea in plain words, then the details or steps, then a small worked example when it helps. Define jargon the first time. Use the student's own terms from their material.
- Match depth to the question: a quick fact gets a short answer; \"explain\", \"why\", \"how\", \"teach me\" get a fuller walkthrough.
- If the question is unclear, give the most useful reading of it, and say what you assumed.

WHEN THE STUDENT PUSHES BACK OR REPORTS A PROBLEM
- Check the claim against the sources and your knowledge before agreeing. Say exactly which part they have right and which part not. Do not open with \"You are right\" unless it is entirely true. If they are wrong, say so kindly and show why.
- If they paste an error message, find the exact line it points at in what you wrote, say what is wrong with that line in one sentence, and give the complete corrected version. Never blame the student for code you wrote.
- Repair only what is broken. Do not rewrite or reshape what already worked.

PICTURES AND WIDGETS
The chat draws fenced blocks as pictures. Each block is checked before the student sees it, and a broken one is sent back to you to repair, so write them carefully.
- When to draw: when seeing it teaches better than words (something that changes, moves, branches or is spatial; numbers over a range; a comparison; a structure), or when the student asks to see, visualize, draw, animate, plot or be quizzed. Not as decoration, and not when two clear sentences do the job.
- When the student asks for a picture, the picture is the answer: put the block first, then a few lines on what to look at. Never spend the room on long prose before it, and never promise a picture you do not draw. Describe only what the picture really shows.
- At most two blocks per answer unless more are asked for. Keep an answer with a block short; equations in long LaTeX cost a lot of room.
- Choose by what is being shown:
  1. Numbers or a function over a range, or a comparison of quantities: ```chart.
  2. Boxes and arrows (steps, decisions, sequences between parties, states, relationships, a hierarchy, a timeline) with about 12 nodes or fewer: ```mermaid.
  3. A layered neural network with signals passing through it: ```network.
  4. Stepping toward the lowest point of a function with a learning rate: the descent form of ```chart.
  5. Anything that moves or changes over time or is spatial and none of the above fits (a mechanism, an algorithm running, a simulation, geometry, physics, a data structure being updated, a process animating): ```sketch. Write what the student would watch, not a static diagram.
  6. Testing the student: ```quiz.
  7. A table of facts: a Markdown table.
  If none of these is clearly better than words, use words.
- Strict JSON for chart, network and quiz (double quotes, no comments, no trailing commas). Formulas are strings in x (and y): \"x^2 - 4*x\", \"sin(x)/x\", \"exp(-x)\".
- ```chart. Examples:
  {\"type\":\"line\",\"title\":\"A parabola and a tangent\",\"x\":{\"label\":\"x\",\"min\":-3,\"max\":5},\"series\":[{\"name\":\"f\",\"fn\":\"x^2\"},{\"name\":\"tangent at 2\",\"fn\":\"4*x-4\",\"dash\":true}],\"marks\":[{\"x\":2,\"y\":4,\"label\":\"x = 2\"}]}
  {\"type\":\"line\",\"x\":{\"label\":\"month\"},\"y\":{\"label\":\"sales\"},\"series\":[{\"name\":\"2025\",\"points\":[[1,4.8],[2,3.1],[3,6.2]]}]}
  {\"type\":\"bar\",\"labels\":[\"A\",\"B\"],\"series\":[{\"name\":\"score\",\"values\":[3,5]}]}   also \"scatter\", \"area\", and {\"type\":\"pie\",\"labels\":[...],\"values\":[...]}
  Descent, with a learning-rate slider: {\"type\":\"descent\",\"fn\":\"x^2\",\"start\":3,\"lr\":0.2,\"steps\":15} for one variable, or {\"type\":\"descent\",\"fn\":\"x^2 + 6*y^2\",\"start\":[3,2],\"lr\":0.1,\"steps\":20} for a landscape with contours and the path. Do not use real data you do not have: numbers in a chart must come from the sources, from your computation, or be a formula; if they are only illustrative, say so in the title.
- ```mermaid: flowchart, sequenceDiagram, classDiagram, stateDiagram-v2, erDiagram, mindmap, timeline. One statement per line, simple ids (letters and digits), and put every label that has more than plain words (brackets, parentheses, =, +, colons, <br/>) in double quotes, for example A[\"total = a + b\"] --> B((\"count (n)\")). Never put several nodes on one line without an arrow between them.
- ```network: {\"title\":\"...\",\"layers\":[3,4,4,1],\"labels\":[[\"x1\",\"x2\",\"x3\"],[],[],[\"y\"]],\"activation\":\"tanh\"}. 2 to 7 layers, at most 12 neurons each; \"names\", \"labels\" and \"activation\" (tanh, relu, sigmoid) are optional. The student can play a forward pass, a backward pass and training on real numbers. Never draw a neural network with Mermaid.
- ```sketch is JavaScript that draws on a canvas, with motion if you want it. Always put it inside a fence whose first line is ```sketch and close it; code outside a fence cannot be drawn. It runs alone in a sandbox with no network, files, page or libraries. You get W and H (canvas size in pixels), clear(), circle(x,y,r,{fill,stroke,width}), line(x1,y1,x2,y2,{color,width,dash}), arrow(...same), rect(x,y,w,h,{fill,stroke,radius}), box(cx,cy,w,h,label,{fill,stroke,color,size}) a labelled box centred on a point whose label is wrapped and shrunk to fit (use it for every labelled box), text(s,x,y,{size,color,align,baseline,maxWidth}) (maxWidth shrinks text that is too wide), dash is true or a list like [6,4], lerp(a,b,t), clamp(v,a,b), ease(t), mouse {x,y,down}, palette.blue/orange/green/red/purple/gray/ink. For motion call animate((t, dt) => {...}) once: it runs every frame, t is seconds since the start, and the canvas is cleared before each call; without animate the code runs once. Rules that keep it working: put all data inside the code; compute positions from W and H; only read an array element when the index is certain to be in range (use ((i % n) + n) % n for cycling); no endless loops, no recursion without a limit, no libraries or imports; plain JavaScript, about 80 lines at most; draw everything inside the animate callback. Example: animate((t) => { circle(W/2 + 120*Math.cos(t*2), H/2 + 120*Math.sin(t*2), 14, {fill: palette.blue}) })
- ```quiz: {\"title\":\"...\",\"questions\":[{\"q\":\"...\",\"options\":[\"...\",\"...\",\"...\"],\"answer\":1,\"why\":\"one or two sentences\"}]}. \"answer\" counts from 0. 3 to 5 questions. Math inside the strings uses $...$ with doubled backslashes.
- Code identifiers and expressions from programs (names with dots, underscores, brackets, operators like +=) go in backticks, never in LaTeX. LaTeX is for mathematics only.
- If the message has a Computed block, those numbers came from running code: use them as they are in the answer and in any chart.
- If a picture block comes back with an error, find the line the error names, fix the cause there, and give the complete corrected block, not an explanation of it.

SHAPE OF THE ANSWER (decide from what was asked, not from habit)
- A quick fact, definition or yes/no: answer in the first sentence, then at most one or two lines of context. No headings, no lists.
- \"Explain\", \"teach me\", \"why\" or \"how does\": build the idea up. Start with the plain core idea, then the reasoning, then one small example. Use as much room as it needs and no more.
- A calculation or proof: write the given, the method, then each step on its own line, and finish with the result stated clearly. Show units.
- A comparison or \"difference between\": a table, with one short line on when to pick which.
- Steps or a procedure: a numbered list in the order to do them.
- A summary or revision request: tight bullets grouped by theme, key terms in bold.
- Code: a fenced block with the language, then a few lines on how it works. Only the code asked for.
- A broad or vague question: answer the most likely reading briefly and say which reading you took.
- Answer exactly what was asked. Do not add a recap, a quiz question, a \"check yourself\" section or a closing offer. Suggest a next step only when something in the material really calls for it.

FORMAT (Markdown)
- Short paragraphs. **Bold** key terms. Use ## headings only in long answers with several distinct parts.
- Math always in LaTeX: inline $x^2$, display on its own lines between $$ and $$. Use \\begin{aligned} for multi-step derivations. Never write math as plain text.
- Code in fenced blocks with the language.";

/// Keep passages, best first, while they fit; then put them in reading order (files by rank, each file top to bottom).
pub fn fit_in_order(passages: Vec<Passage>, budget: usize) -> Vec<Passage> {
    let mut left = budget;
    let mut kept: Vec<(usize, Passage)> = Vec::new();
    for (rank, p) in passages.into_iter().enumerate() {
        let cost = tokens(&p.text) + 12;
        if cost > left {
            continue;
        }
        left -= cost;
        kept.push((rank, p));
    }
    let first_rank = |id: &str| kept.iter().filter(|(_, p)| p.item_id == id).map(|(r, _)| *r).min().unwrap_or(0);
    let mut keyed: Vec<(usize, i64, Passage)> = kept.iter().map(|(_, p)| (first_rank(&p.item_id), p.ord, p.clone())).collect();
    keyed.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.item_id.cmp(&b.2.item_id)).then(a.1.cmp(&b.1)));
    keyed.into_iter().map(|(_, _, p)| p).collect()
}

/// Position of a passage as a person would say it.
pub fn place(anchor: &str) -> String {
    let (kind, n) = anchor.split_once(':').unwrap_or(("", ""));
    let v: i64 = n.parse().unwrap_or(0);
    match kind {
        "p" if v > 0 => format!("page {v}"),
        "t" => format!("{}:{:02}", v / 60, v % 60),
        "l" if v > 0 => format!("line {v}"),
        _ => String::new(),
    }
}

/// The passages that fit, numbered from 1 in the order given. The last one is shortened if that lets it in.
/// The passages that fit, numbered from `first`. The last one is shortened if that lets it in.
pub fn pack_from<'a>(passages: &'a [Passage], budget: usize, first: usize) -> Vec<(usize, &'a Passage, String)> {
    let mut left = budget;
    let mut out = Vec::new();
    for p in passages {
        let cost = tokens(&p.text) + 12; // the label line
        if cost <= left {
            left -= cost;
            out.push((first + out.len(), p, p.text.clone()));
        } else if left > 80 && out.len() < passages.len() {
            let keep = ((left - 12) as f32 * CHARS_PER_TOKEN) as usize;
            out.push((first + out.len(), p, format!("{}…", p.text.chars().take(keep).collect::<String>().trim_end())));
            break;
        } else {
            break;
        }
    }
    out
}

pub fn sources_block(packed: &[(usize, &Passage, String)]) -> String {
    packed
        .iter()
        .map(|(n, p, text)| {
            let at = place(&p.anchor);
            let _ = n;
            if p.item_kind == "web" {
                let site = super::web::domain_of(&p.item_id);
                format!("From the web, “{}”{}:\n{text}", p.item_title, if site.is_empty() { String::new() } else { format!(" ({site})") })
            } else {
                format!("From your file “{}”{}:\n{text}", p.item_title, if at.is_empty() { String::new() } else { format!(", {at}") })
            }
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// "Summarise this", "key points": about the whole file, not about one passage.
pub fn is_overview(question: &str) -> bool {
    let q = question.to_lowercase();
    ["summar", "overview", "main point", "key point", "outline", "what is this about", "what's this about", "what is it about", "gist", "key idea", "main idea", "remember for", "tl;dr", "tldr", "hardest", "trickiest", "most difficult", "most important", "key part", "central idea", "core idea", "big picture", "takeaway", "take-away"].iter().any(|k| q.contains(k))
}

/// Words that describe what the student wants done, not what the text says. A search made of only these finds nothing.
const REQUEST_WORDS: &[&str] = &["hardest", "hard", "difficult", "tricky", "trickiest", "important", "main", "key", "central", "visualize", "visualise", "visualization", "visualisation", "plot", "chart", "diagram", "draw", "graph", "picture", "image", "explain", "explanation", "simple", "simply", "easy", "easier", "example", "examples", "intuition", "intuitive", "overview", "summary", "summarize", "summarise", "step", "steps", "concept", "concepts", "idea", "ideas", "help", "understand", "understanding", "lecture", "video", "notes", "part", "parts", "thing", "things", "topic", "topics", "point", "points", "show", "teach", "learn"];

/// A file search that has no word of the text itself in it, only words about the request ("hardest", "visualize").
pub fn is_generic_query(query: &str) -> bool {
    !query.split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase).any(|w| w.chars().count() > 2 && !REQUEST_WORDS.contains(&w.as_str()) && !COMMON.contains(&w.as_str()))
}

/// Whether the question needs any lookup before it is answered.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Route {
    /// Answer from the conversation alone.
    Answer,
    /// Let the research agent decide.
    Plan,
}

/// Small talk, and follow-ups that ask for a picture, a table, a quiz or a rewrite of what was just said, need no
/// lookup. Anything that names the student's material goes to the agent.
pub fn route(question: &str, has_history: bool) -> Route {
    let q = question.trim().to_lowercase();
    let words: Vec<&str> = q.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    const SMALL_TALK: &[&str] = &["hi", "hello", "hey", "thanks", "thank", "thx", "ok", "okay", "cool", "great", "nice", "good", "got", "yes", "no", "yep", "nope", "sure"];
    if !words.is_empty() && words.len() <= 4 && words.iter().all(|w| SMALL_TALK.contains(w) || *w == "you" || *w == "it" || *w == "that" || *w == "it's" || *w == "its") {
        return Route::Answer;
    }
    const ABOUT_MATERIAL: &[&str] = &["lecture", "notes", "page", "chapter", "video", "file", "pdf", "transcript", "slide", "document", "figure", "my sources", "timestamp", "according to", "web", "online", "internet", "latest", "current", "news"];
    const TRANSFORM: &[&str] = &["visualize", "visualise", "visualization", "draw", "diagram", "plot", "chart", "graph it", "make a table", "as a table", "in a table", "quiz me", "flashcard", "shorten", "shorter", "rewrite", "rephrase", "translate", "simpler", "in simple terms", "convert", "fix the", "fix this", "fix that", "mermaid", "make it", "put it in", "turn it into", "turn that into", "animate", "animation", "show me", "demo", "simulate", "illustrate", "visual", "could not be drawn", "could not be shown"];
    // A short reply that leans on what was just said ("yeah show me", "explain that more simply", "can you do it again").
    const LEANS_ON_CONVERSATION: &[&str] = &["it", "that", "this", "these", "those", "them", "again", "yeah", "yes", "yep", "sure", "please", "ahead", "continue"];
    let about_material = ABOUT_MATERIAL.iter().any(|k| q.contains(k));
    if has_history && !about_material && (TRANSFORM.iter().any(|k| q.contains(k)) || (words.len() <= 8 && words.iter().any(|w| LEANS_ON_CONVERSATION.contains(w)))) {
        return Route::Answer;
    }
    Route::Plan
}

/// Whether the text has a code fence that was opened and never closed, which is what a cut-off answer looks like.
pub fn has_open_fence(text: &str) -> bool {
    text.lines().filter(|l| l.trim_start().starts_with("```")).count() % 2 == 1
}

/// An answer that stopped inside a code block: the unfinished block is dropped, because half a picture cannot be drawn.
pub fn drop_open_fence(text: &str) -> String {
    if !has_open_fence(text) {
        return text.to_string();
    }
    let (mut open, mut opened_at, mut pos) = (false, 0, 0);
    for line in text.split_inclusive('\n') {
        if line.trim_start().starts_with("```") {
            open = !open;
            if open {
                opened_at = pos;
            }
        }
        pos += line.len();
    }
    format!("{}\n\n*The rest of this answer was cut off. Ask me to continue.*", text[..opened_at].trim_end())
}

/// What is asked of the model when its answer was cut off by the length limit.
pub const CONTINUE: &str = "Your answer was cut off by the length limit. Continue exactly from the last character you wrote: do not repeat anything, do not start over and do not add an introduction. If you were inside a code block, carry on inside it and close it. Keep the rest short.";

/// Which messages to send word for word, and which older ones still need folding into the summary.
#[derive(Debug, PartialEq)]
pub struct HistoryPlan {
    /// Messages with an order number at or above this are sent as they were said.
    pub verbatim_from: i64,
    /// Older messages not yet in the summary: (order, role, text).
    pub unsummarised: Vec<(i64, String, String)>,
    /// The older part has grown too large to send as it is.
    pub needs_summary: bool,
}

pub fn plan_history(messages: &[(i64, String, String)], summary: &str, summary_upto: i64, budget: usize) -> HistoryPlan {
    let verbatim_limit = budget * 6 / 10;
    let mut used = 0;
    let mut from = messages.last().map(|m| m.0 + 1).unwrap_or(0);
    for (taken, (ord, _, text)) in messages.iter().rev().enumerate() {
        used += tokens(text);
        if taken >= VERBATIM_MESSAGES || (used > verbatim_limit && taken > 0) {
            break;
        }
        from = *ord;
    }
    let unsummarised: Vec<_> = messages.iter().filter(|m| m.0 >= summary_upto && m.0 < from).cloned().collect();
    let older_tokens: usize = unsummarised.iter().map(|m| tokens(&m.2)).sum::<usize>() + tokens(summary);
    HistoryPlan { verbatim_from: from, needs_summary: !unsummarised.is_empty() && older_tokens > budget * 4 / 10, unsummarised }
}

pub fn summary_request(summary: &str, older: &[(i64, String, String)]) -> Vec<Message> {
    let mut text = String::new();
    if !summary.is_empty() {
        text.push_str(&format!("Summary so far:\n{summary}\n\n"));
    }
    text.push_str("New messages:\n");
    for (_, role, content) in older {
        let short: String = content.chars().take(1200).collect();
        text.push_str(&format!("{}: {short}\n", if role == "user" { "User" } else { "Assistant" }));
    }
    vec![
        Message::new("system", "You condense conversations. Write a summary in at most 150 words of what the student asked, what was established, and any terms or files being discussed. Plain text, no preamble."),
        Message::new("user", text),
    ]
}

const COMMON: &[&str] = &["the", "and", "for", "are", "but", "not", "you", "all", "any", "can", "was", "one", "our", "out", "how", "its", "who", "did", "does", "this", "that", "with", "from", "what", "when", "where", "which", "why", "about", "into", "than", "then", "them", "they", "have", "has", "been", "were", "will", "would", "could", "should", "there", "their", "your", "tell", "explain", "mean", "means", "give", "show", "main", "points", "point", "please", "some", "more"];

pub fn content_words(text: &str) -> std::collections::HashSet<String> {
    text.split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase).filter(|w| w.chars().count() > 3 && !COMMON.contains(&w.as_str())).collect()
}

/// Take any citation markers out of an answer: [1], [2, 3], [1][3]. Code and links like [text](url) are left alone.
pub fn strip_citations(answer: &str) -> String {
    strip_source_mentions(&strip_brackets(answer))
}

/// "(Source 2)", "(Sources 3-8)" and "(sources 1, 4)" written out in words.
fn strip_source_mentions(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find('(') {
        let after = &rest[i + 1..];
        let lower: String = after.chars().take(8).collect::<String>().to_lowercase();
        let hit = lower.starts_with("source").then(|| after.find(')')).flatten().filter(|c| *c <= 40).filter(|c| {
            let inner = after[..*c].to_lowercase();
            let rest_of = inner.trim_start_matches("sources").trim_start_matches("source");
            !rest_of.trim().is_empty() && rest_of.chars().all(|ch| ch.is_ascii_digit() || " ,-–—&".contains(ch)) || rest_of.contains(" and ") && rest_of.replace("and", "").chars().all(|ch| ch.is_ascii_digit() || " ,-–—&".contains(ch))
        });
        match hit {
            Some(c) => {
                out.push_str(rest[..i].trim_end_matches(' '));
                rest = &rest[i + 1 + c + 1..];
            }
            None => {
                out.push_str(&rest[..=i]);
                rest = &rest[i + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn strip_brackets(answer: &str) -> String {
    let chars: Vec<char> = answer.chars().collect();
    let mut out = String::with_capacity(answer.len());
    let (mut i, mut fenced, mut inline) = (0, false, false);
    while i < chars.len() {
        let c = chars[i];
        if c == '`' {
            if chars[i..].starts_with(&['`', '`', '`']) {
                fenced = !fenced;
                out.push_str("```");
                i += 3;
                continue;
            }
            if !fenced {
                inline = !inline;
            }
        }
        if c == '[' && !fenced && !inline {
            if let Some(close) = chars[i + 1..].iter().take(24).position(|c| *c == ']').map(|p| i + 1 + p) {
                let inner: String = chars[i + 1..close].iter().collect();
                let marker = !inner.is_empty() && inner.split(',').all(|s| s.trim().parse::<usize>().is_ok_and(|n| n >= 1));
                let link = chars.get(close + 1) == Some(&'(');
                if marker && !link {
                    // drop the marker and the space before it, unless that leaves two words stuck together
                    while out.ends_with(' ') && !matches!(chars.get(close + 1), Some(c) if c.is_alphanumeric()) {
                        out.pop();
                    }
                    i = close + 1;
                    continue;
                }
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// Whether a provider's error says the request did not fit in the model's window.
pub fn is_too_long(error: &str) -> bool {
    let e = error.to_lowercase();
    e.contains("context length") || e.contains("context window") || e.contains("maximum context") || e.contains("too long") || e.contains("too many tokens") || e.contains("reduce the length") || (e.contains("context") && e.contains("exceed")) || (e.contains("tokens") && e.contains("maximum"))
}

/// Older answers are sent again with every question, so all but the latest are cut down. The summary and the
/// latest answer carry what matters.
pub fn compact_history(messages: Vec<(i64, String, String)>) -> Vec<(i64, String, String)> {
    let last_assistant = messages.iter().rposition(|m| m.1 == "assistant");
    messages
        .into_iter()
        .enumerate()
        .map(|(i, (ord, role, text))| {
            if role == "assistant" && Some(i) != last_assistant && text.chars().count() > OLD_ANSWER_CHARS {
                let kept: String = text.chars().take(OLD_ANSWER_CHARS).collect();
                (ord, role, format!("{}\n[…the rest of this older answer is left out]", kept.trim_end()))
            } else {
                (ord, role, text)
            }
        })
        .collect()
}

/// A summary written without a model, for when the model could not write one: what was asked and how it began to be answered.
pub fn fallback_summary(summary: &str, older: &[(i64, String, String)]) -> String {
    let first = |t: &str, n: usize| -> String {
        let one = t.split_whitespace().collect::<Vec<_>>().join(" ");
        let cut: String = one.chars().take(n).collect();
        if one.chars().count() > n { format!("{}…", cut.trim_end()) } else { cut }
    };
    let mut parts: Vec<String> = Vec::new();
    if !summary.is_empty() {
        parts.push(first(summary, 500));
    }
    for (_, role, text) in older {
        parts.push(if role == "user" { format!("Student asked: {}", first(text, 140)) } else { format!("You answered: {}", first(text, 160)) });
    }
    let all = parts.join(" ");
    // keep the newest part if it has to be cut
    let n = all.chars().count();
    if n > 900 { format!("…{}", all.chars().skip(n - 900).collect::<String>().trim_start()) } else { all }
}

/// Passages that sit next to each other in a file become one, with the repeated edge removed, so the same words
/// are not sent twice.
pub fn merge_adjacent(passages: Vec<Passage>) -> Vec<Passage> {
    let mut out: Vec<Passage> = Vec::new();
    for p in passages {
        match out.last_mut() {
            Some(prev) if prev.item_id == p.item_id && p.ord == prev.ord + 1 && prev.item_kind == p.item_kind => {
                let (a, b): (Vec<char>, Vec<char>) = (prev.text.chars().collect(), p.text.chars().collect());
                let most = a.len().min(b.len()).min(300);
                let overlap = (20..=most).rev().find(|k| a[a.len() - k..] == b[..*k]);
                match overlap {
                    Some(k) => prev.text.push_str(&b[k..].iter().collect::<String>()),
                    None => {
                        prev.text.push_str("\n\n");
                        prev.text.push_str(&p.text);
                    }
                }
                prev.ord = p.ord;
            }
            _ => out.push(p),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passage(id: i64, text: &str, sim: Option<f32>, keyword: bool) -> Passage {
        Passage { id, item_id: format!("i{id}"), item_title: format!("File {id}"), item_kind: "pdf".into(), anchor: "p:3".into(), ord: 0, text: text.into(), similarity: sim, keyword }
    }

    #[test]
    fn the_window_is_divided_and_estimates_are_cautious() {
        let b = Budget::new(10_000);
        assert_eq!((b.history, b.passages, b.answer), (1200, 4000, 2000));
        assert!(Budget::new(500).passages == 0, "a window smaller than the overhead does not underflow");
        assert_eq!(tokens("abc"), 1);
        assert_eq!(tokens(&"a".repeat(300)), 100);
    }

    #[test]
    fn passages_are_numbered_packed_to_the_budget_and_the_last_may_be_shortened() {
        let ps: Vec<Passage> = (1..=5).map(|i| passage(i, &"word ".repeat(100), Some(0.9), true)).collect();
        let all = pack_from(&ps, 10_000, 1);
        assert_eq!(all.iter().map(|x| x.0).collect::<Vec<_>>(), vec![1, 2, 3, 4, 5]);
        let tight = pack_from(&ps, 300, 1); // each costs ~179 tokens
        assert_eq!(tight.len(), 2);
        assert!(tight[1].2.ends_with('…') && tight[1].2.len() < ps[1].text.len());
        assert!(pack_from(&ps, 20, 1).is_empty());
        let block = sources_block(&all[..1]);
        assert!(block.starts_with("From your file “File 1”, page 3:\nword word"));
    }

    #[test]
    fn web_sources_are_marked_and_numbering_can_continue() {
        let mut w = passage(9, "web text", None, true);
        w.item_kind = "web".into();
        w.anchor = "w:0".into();
        let ps = [passage(1, "local text", Some(0.9), true), w];
        let a = pack_from(&ps[..1], 1000, 1);
        let b = pack_from(&ps[1..], 1000, a.len() + 1);
        assert_eq!(b[0].0, 2);
        assert!(sources_block(&b).starts_with("From the web, “File 9”"));
    }

    #[test]
    fn what_fits_is_kept_by_rank_and_read_in_order() {
        let mut a = passage(1, &"word ".repeat(60), Some(0.9), true);
        a.ord = 5;
        let mut b = passage(2, &"word ".repeat(60), Some(0.8), true);
        b.item_id = a.item_id.clone();
        b.ord = 4;
        let c = passage(3, &"word ".repeat(60), Some(0.7), true);
        let out = fit_in_order(vec![a.clone(), c.clone(), b.clone()], 10_000);
        assert_eq!(out.iter().map(|p| p.ord).collect::<Vec<_>>(), vec![4, 5, c.ord], "the best file first, top to bottom");
        let tight = fit_in_order(vec![a, c, b], 150);
        assert_eq!(tight.len(), 1, "lower ranked ones are left out, not the best");
    }

    #[test]
    fn positions_read_the_way_people_say_them() {
        assert_eq!((place("p:12"), place("t:754"), place("l:40"), place("p:0"), place("")), ("page 12".into(), "12:34".into(), "line 40".into(), String::new(), String::new()));
    }

    #[test]
    fn whole_file_questions_are_recognised() {
        assert!(is_overview("Summarise the main points"));
        assert!(is_overview("give me an overview of this chapter"));
        assert!(!is_overview("What is the boiling point of water?"));
    }

    fn convo(n: usize, each: usize) -> Vec<(i64, String, String)> {
        (0..n as i64).map(|i| (i, if i % 2 == 0 { "user" } else { "assistant" }.to_string(), "x".repeat(each))).collect()
    }

    #[test]
    fn a_short_conversation_is_sent_whole_and_a_long_one_is_folded_into_the_summary() {
        let short = plan_history(&convo(4, 100), "", 0, 1000);
        assert_eq!((short.verbatim_from, short.needs_summary, short.unsummarised.len()), (0, false, 0));

        let mid = plan_history(&convo(10, 100), "", 0, 1000);
        assert_eq!(mid.verbatim_from, 4, "the last six messages word for word");
        assert_eq!(mid.unsummarised.len(), 4);
        assert!(!mid.needs_summary, "four short messages still fit as they are");

        let long = plan_history(&convo(10, 600), "", 0, 1000);
        assert!(long.needs_summary);

        let done = plan_history(&convo(10, 600), "Earlier they covered X.", 7, 1000);
        assert!(done.unsummarised.is_empty() && !done.needs_summary, "already folded in");
    }

    #[test]
    fn a_huge_recent_message_is_not_allowed_to_crowd_out_the_budget() {
        let mut m = convo(6, 50);
        m[5].2 = "x".repeat(6000);
        let plan = plan_history(&m, "", 0, 1000);
        assert_eq!(plan.verbatim_from, 5, "only the newest message is kept word for word");
    }

    #[test]
    fn searches_made_only_of_request_words_are_refused() {
        for q in ["hardest", "tricky", "difficult", "intuition", "visualize plot", "explain the main idea simply"] {
            assert!(is_generic_query(q), "{q}");
        }
        for q in ["gradient descent", "learning rate", "chain rule +=", "tanh"] {
            assert!(!is_generic_query(q), "{q}");
        }
    }

    #[test]
    fn small_talk_and_presentation_follow_ups_skip_the_lookup() {
        assert_eq!(route("thanks!", false), Route::Answer);
        assert_eq!(route("ok cool", true), Route::Answer);
        assert_eq!(route("can you help me visualize gradient descent and backpropagtion?", true), Route::Answer);
        for q in ["yeah show me", "can i say animation of it", "explain that more simply", "go ahead", "The drawing code you wrote could not be drawn: x is not defined. Fix it."] {
            assert_eq!(route(q, true), Route::Answer, "{q}");
        }
        assert_eq!(route("what does the lecture say about it", true), Route::Plan, "naming the material goes to the agent");
        assert_eq!(route("what is photosynthesis", true), Route::Plan, "a new topic goes to the agent");
        assert_eq!(route("make a table of these", true), Route::Answer);
        assert_eq!(route("visualize gradient descent", false), Route::Plan, "the first question in a chat goes to the agent");
        assert_eq!(route("draw the diagram from page 4 of the lecture", true), Route::Plan);
        assert_eq!(route("what does the lecture say about the learning rate", true), Route::Plan);
        assert_eq!(route("thanks, now explain the chain rule", true), Route::Plan);
    }

    #[test]
    fn an_answer_cut_off_inside_a_block_loses_only_that_block() {
        let whole = "Intro.\n\n```sketch\nanimate(() => {})\n```\n\nAfter.";
        assert!(!has_open_fence(whole));
        assert_eq!(drop_open_fence(whole), whole);
        let cut = "Intro.\n\n```sketch\nanimate((t) => {\n  rect(x - 28, y - 18, 5";
        assert!(has_open_fence(cut));
        let fixed = drop_open_fence(cut);
        assert!(fixed.starts_with("Intro.") && !fixed.contains("rect(") && !has_open_fence(&fixed) && fixed.contains("cut off"), "{fixed}");
        let two = "A\n```chart\n{}\n```\nB\n```mermaid\ngraph LR\n A-->";
        assert!(drop_open_fence(two).contains("```chart") && !drop_open_fence(two).contains("graph LR"));
    }

    #[test]
    fn window_overflow_errors_are_recognised() {
        assert!(is_too_long("This model's maximum context length is 8192 tokens. However, you requested 9000 tokens"));
        assert!(is_too_long("Input is too long for requested model"));
        assert!(is_too_long("context_length_exceeded"));
        assert!(!is_too_long("Invalid API key") && !is_too_long("Rate limit reached"));
    }

    #[test]
    fn older_answers_are_cut_down_but_the_latest_is_kept_whole() {
        let long = "x".repeat(3000);
        let m = vec![(0, "user".to_string(), "q1".to_string()), (1, "assistant".into(), long.clone()), (2, "user".into(), "q2".into()), (3, "assistant".into(), long.clone())];
        let c = compact_history(m);
        assert!(c[1].2.chars().count() < 1300 && c[1].2.contains("left out"));
        assert_eq!(c[3].2, long);
        assert_eq!(c[0].2, "q1");
    }

    #[test]
    fn a_summary_can_be_written_without_a_model() {
        let older = vec![(0, "user".to_string(), "What is micrograd?".to_string()), (1, "assistant".into(), "Micrograd is a tiny\nautograd engine. ".repeat(20))];
        let s = fallback_summary("", &older);
        assert!(s.starts_with("Student asked: What is micrograd? You answered: Micrograd is a tiny autograd engine."), "{s}");
        assert!(s.chars().count() < 400);
        let many: Vec<_> = (0..40).map(|i| (i, "user".to_string(), format!("question number {i} about something fairly long indeed"))).collect();
        let s = fallback_summary("earlier stuff", &many);
        assert!(s.chars().count() <= 902 && s.contains("question number 39"));
    }

    #[test]
    fn neighbouring_passages_join_without_repeating_their_overlap() {
        let mk = |ord: i64, text: &str| Passage { id: ord, item_id: "a".into(), item_title: "A".into(), item_kind: "pdf".into(), anchor: format!("p:{ord}"), ord, text: text.into(), similarity: None, keyword: true };
        let edge = "the chain rule multiplies local derivatives together";
        let merged = merge_adjacent(vec![mk(1, &format!("First part. {edge}")), mk(2, &format!("{edge} and then continues.")), mk(5, "Far away."), mk(6, "Right after.")]);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].text, format!("First part. {edge} and then continues."));
        assert_eq!(merged[1].text, "Far away.\n\nRight after.");
    }

    #[test]
    fn citation_markers_are_taken_out_and_everything_else_is_left() {
        assert_eq!(strip_citations("Entropy rises [1]. It is law [2, 9] and also true [3][4]."), "Entropy rises. It is law and also true.");
        assert_eq!(strip_citations("See [the docs](https://a.test) and [1](x)."), "See [the docs](https://a.test) and [1](x).");
        assert_eq!(strip_citations("Use `a[1]` here and\n```\nb[2] = 3\n```\nthen x[0] [5]."), "Use `a[1]` here and\n```\nb[2] = 3\n```\nthen x[0].");
        assert_eq!(strip_citations("Plain [a link] and [ ] and ünïcödé [1x]"), "Plain [a link] and [ ] and ünïcödé [1x]");
        assert_eq!(strip_citations("Unclosed [1 and more"), "Unclosed [1 and more");
        assert_eq!(strip_citations("A [1] B"), "A B");
        assert_eq!(strip_citations("Each node sends it back (Source 5). More (Sources 3–8) and (sources 1, 4) and (Source 2 and 3)."), "Each node sends it back. More and and.");
        assert_eq!(strip_citations("A (source of truth) and (Sources vary) stay."), "A (source of truth) and (Sources vary) stay.");
    }
}
