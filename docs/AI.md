# AI in Study Hub

One assistant: a chat that reads your files, looks things up when that helps, and teaches. There is no local model and no Studio.

## 1. Providers and models
- OpenRouter (`https://openrouter.ai/api/v1`) or NVIDIA NIM (`https://integrate.api.nvidia.com/v1`). Both speak the OpenAI chat API, so one client serves both.
- Keys live in the system credential store (`openrouter_api_key`, `nvidia_api_key`, optional `tinyfish_api_key` and `exa_api_key`). Never shown again after saving.
- Settings: provider (`ai_mode`), one chat model per provider (`openrouter_model`, `nim_model`), and an optional vision model (`vision_model`; empty means the chat model if it can see).
- The model list comes from the provider (`/models`), is cached ten minutes, and is searchable. A few suggested models are always offered, and any name can be typed by hand. NVIDIA's list does not say which models see images, so that is judged from the name.
- Reasoning models' `<think>` text is dropped. A refused JSON mode falls back to plain text. 429 and 5xx are retried with backoff and the provider's own message is shown.

## 2. What it can read
- Everything is cut into passages (SQLite FTS5, porter stemming, bm25). Retrieval is keyword only; meaning search was removed with the local engine. The agent makes up for it by rewording searches, reading around hits, reading ranges and skimming.
- PDF text comes from pdf.js in the window. Pages with no text are remembered (`doc_pages`, `page_gaps`). A vision model can read them (section 5); what it reads is stored (`ocr_pages`) and indexed.
- Videos: captions first, otherwise local speech-to-text (managed yt-dlp, ffmpeg, whisper.cpp). This is not the language model.

## 3. How a question runs
1. Condense old conversation if it has grown long.
2. Fetch captions for chosen videos that have no transcript.
3. A first look: search with the question, or skim a file for overview questions.
4. The research agent (up to 7 actions, JSON, one per turn): `search`, `read` (around a passage), `read_file` (from page, time or line), `skim`, `look` (page pictures), `web`, `open`, `answer`. It sees the files in scope with their state (no transcript, scanned pages), what it has found, and what it has already done, so it does not repeat itself.
5. The tutor prompt writes the answer from the best passages that fit, in reading order, with numbered sources.

## 4. Web
- Per message: Auto (the agent decides: files don't cover it, anything current, errors and how-tos, or the user asks), On (always search; "search the web" in a question also turns it on), Off.
- Search uses TinyFish or Exa if a key is saved, otherwise DuckDuckGo, with Wikipedia as a fallback when DuckDuckGo blocks. After a web search the top two pages are read; the agent can open others. Pages are cached for a day. Only public addresses are opened. Page text is treated as data, never as instructions.
- The agent is told to write specific queries and to add a forum (Stack Overflow, Reddit, GitHub issues, Math Stack Exchange) for problems.

## 5. Scanned pages and figures
- The backend asks the window to draw a page (`render-page` event), the window answers with a JPEG (`ai_deliver_page`), and the vision model transcribes it (LaTeX for maths, Markdown for tables, descriptions for figures).
- In the agent this is `look`. In the PDF view a banner offers "Read scanned pages with AI" (up to 60 pages per run, stopping on the first provider error).

## 6. Answers
- Direct answer first, then the idea, details, an example. Markdown, tables, fenced code, LaTeX maths (KaTeX). There are no citation numbers or source lists: the model says where something comes from in words ("your notes say…") and labels what is its own knowledge. Any stray `[n]` marker is stripped (`strip_citations`).

## 7. Limits worth knowing
- Context is assumed to be 32k tokens whatever the model offers.
- The agent loop was tested piece by piece, not against live models; behaviour depends on the model chosen. Larger, newer models plan and write better.

## Web search services and quota (update35)

Order tried: TinyFish, Exa (each only if a key is saved), then DuckDuckGo, then Wikipedia.

- `llm/quota.rs` is plain logic (no network): per-service counters (today, this month), a "do not try before" time, and how an error answer is read (`classify`). Counters and pauses are saved in the `web_quota` setting, so they survive a restart.
- TinyFish free plan: 12,000 searches a day, 30 a minute, resets 00:00 UTC. The app paces itself to 28 a minute. A 429 with `free_allowance_exhausted`, or a 402, pauses it until 00:00 UTC.
- Exa free plan: $10 credit a month (about 1,400 searches at $7 per 1,000) plus a one-time $10 bonus, 10 requests a second. A 402 pauses it until the 1st of next month (UTC). The app asks for no page text, because contents are billed separately.
- A paused service is asked again at least every 6 hours, in case the allowance was topped up, and always after its reset time. A 429 without an exhausted code is treated as "busy" and retried after `Retry-After` (30 s by default). A 401 pauses the service for 10 minutes and shows "key was refused" in Settings.
- When every service fails, the agent is told not to search again, the answer prompt gets a line saying the web was wanted but unavailable, and the answer says so and labels what comes from the model's own knowledge. Searching resumes by itself when a service becomes usable.
- Settings → Web search shows each service, its state and what this app has used (`web_status` command). The service's own account page is the authority on what is really left; the app's counts only cover searches made from it.

## Speed

Everything is async on tokio. Independent waits run side by side: web pages (3 at a time), caption downloads (2), scanned pages read by the vision model (3). Web searches stay one at a time on purpose, so free allowances are not spent on duplicate searches.

## Deciding about tools (update36)

- There is no web switch in the chat. The agent decides. A question that says "search the web" forces one search; one that says "don't search the web", "offline" or "only my notes" turns the web off (`web::mode_for`).
- The planner prompt (`PLANNER` in `agent.rs`) is a decision list: answer straight away for chat, arithmetic and well-known concepts; use the files for questions about their material; use the web only for things that change, specific errors, unsure facts, explicit requests, or when the files do not cover it.
- Hard limits per question, enforced in code and shown to the planner each turn: 6 actions, 2 web searches, 4 web pages, 3 page looks. Repeated queries are refused.

## Context: what is sent and what happens when it fills (update37)

The model's window comes from the provider's model list (OpenRouter gives `context_length`; NVIDIA NIM does not, so 32,000 is assumed), kept between 8,192 and 64,000 tokens. Tokens are estimated as characters ÷ 3, which errs high. After 2,000 tokens kept for the instructions and question, the rest is split: history 15%, sources 50%, answer 25% (answer capped at 4,000).

- History: the last up to 6 messages are sent whole while they fit 60% of the history share. Older answers are cut to 1,200 characters (`compact_history`); the latest answer stays whole. When the older part exceeds 40% of the share it is condensed into a running summary. If the model returns no summary (a reasoning model can spend a small allowance on thinking), a summary is made without the model (`fallback_summary`), so history always shrinks.
- Sources: passages are ranked by weight and the best that fit are kept; neighbouring passages are merged with their overlap removed (`merge_adjacent`); the last one may be shortened.
- Follow-ups skip the automatic first search of the files; the planner sees the latest answer (900 characters) and decides whether anything new is needed.
- If the provider still says the request is too long, the answer is retried once with half the source budget.
- Answers never carry citations: source labels are not numbered and `(Source 3)` style mentions are stripped.

## Tools and visuals (update 38)

**Research tools** (the agent picks; code enforces limits): search/read/skim/look over the student's files, `web` (TinyFish → Exa → DuckDuckGo → Wikipedia) and `run` (JavaScript in a sandboxed Web Worker: no network or storage, 6 s, 6000 chars out, at most 2 programs). Results of `run` reach the writer as "Computed by running code" so numbers are exact.

**Guards in code, not in the prompt**: ≤3 file searches, a weak-streak stop (two searches adding ≤1 new passage), refusal of queries made only of request words ("hardest", "explain"), ≤2 web searches, ≤4 pages, ≤3 looks. `route()` skips research entirely for small talk and for presentation follow-ups (visualize, draw, table, quiz, rewrite) that don't name the material.

**Presentation tools** (the writer emits fenced blocks; the chat renders them): ```chart (line/bar/scatter/area/pie, formulas via a safe evaluator, marks), ```chart with `"type":"descent"` (1D curve or 2D contour landscape, learning-rate and steps sliders, divergence warning), ```mermaid (validated with `mermaid.parse`, rendered one at a time; on error shows the message and an "Ask the AI to fix it" button), ```quiz (one question at a time, score). Tables are Markdown. A bad block never breaks the answer; it shows an error box.

**Context**: history is compacted, passages and answer budgets are derived from the model's context window, and an overflow error retries once with half the passage budget.

Not implemented: Python execution (Pyodide could be added later), an "open in Canvas" button on diagrams.

### Network and sketch blocks (update 41)

- ```network: an animated neural-network picture (circles, weighted lines, forward and backward pass, Train button). Weights, inputs and gradients are real numbers from a seeded tiny network, computed in the widget.
- ```sketch: JavaScript the AI writes to draw and animate on a canvas. It runs in a Worker on an OffscreenCanvas with the network, storage and file APIs removed; a watchdog stops it after 3 s without a finished frame; it pauses when scrolled out of view or when Pause is pressed. Errors show the message and an "Ask the AI to fix it" button.
- File names must never differ only by letter case (Windows treats `Chart.tsx` and `chart.ts` as the same module name for `./Chart`).

### Reliability of answers and pictures (update 42)

- **Cut-off answers**: the stream's `finish_reason` is read. If the model stopped because of the length limit, it is asked to continue from the last character (up to twice). An answer still ending inside a code block loses only that block.
- **Checked pictures**: before an answer is saved, every `chart`, `mermaid`, `quiz`, `network` and `sketch` block is checked in the window (parsers, `mermaid.parse`, and a hidden run of each sketch at 8 moments of its animation). A failing block goes back to the model with the exact error (with the line and its text for sketches) and the exact code, up to twice, and the repaired block replaces it. An unanswered check never delays an answer.
- **Fix button** sends the exact block with the error, so the model repairs real code instead of guessing.
- **Router** also skips research for short replies that lean on the conversation ("yeah show me", "do it again") and for fix requests.
- **Prompt**: picture choice is by what is shown (data, structure, motion, test), with no example-specific wording.
- Sketch frame time never runs backwards (a negative first frame had made `Math.floor(t) % n` negative).

### Misfenced pictures and sketch helpers (update 43)

- `visuals::normalize` runs before the pictures are checked: animation code written without a fence is fenced as `sketch` (only when it contains `animate(` and drawing calls, and the prose around it is kept); a block labelled `json`, `js` or nothing gets `chart`, `network`, `quiz`, `mermaid` or `sketch` from its content.
- Sketch helpers are lenient about options (`dash: true`, a number or a list; non-object options are ignored) and gained `box(cx, cy, w, h, label, opts)` (wraps and shrinks its label to fit) and `text(..., {maxWidth})`.

## Update 44: AI belongs to the open file

- There is no global Ask page any more, and no "whole library" scope. The AI panel exists only while a file or video is
  open. That item is the **focus**: always the first source, locked in the source bar. Other files, folders or tags are
  added by hand with "+ Add sources" and removed again with ✕.
- Chats are kept per focus. Opening an item shows its latest chat (and the extra sources that chat had); older chats about
  it are in the panel's menu. Chats from the old global page stay in the database but are not listed.
- A question with no source at all is refused with "Open a file or video and ask from there." The planner and the writer are
  told which file is open ("the question is about it unless it names something else; the others were added for context").
  If the open video has no transcript and nothing was found, the offer to transcribe it is still made.
- Retrieval: for each file search the model writes up to three other wordings (terms the source itself would use) and a
  short sample answer. The question, the wordings and the sample answer are all searched (keywords, weights 1.0 / 0.8 / 0.7)
  and the rankings merged (reciprocal rank fusion); the top 24 are shown to the model in short form and it picks the ones
  that help. Any failure in those two model steps falls back to the plain search. The per-file cap now only spreads
  results over files and no longer cuts a search inside one long file to four passages.
- Vector (meaning) search in the core is unchanged but dormant: nothing in the app computes embeddings yet, so the
  sample answer works through the keyword channel. If an embedder is added, `Query.vec` is where it plugs in.

## Update 45: no false "not from your files" on follow-ups
- "Nothing was looked up" is now told apart from "looked and found nothing". When the agent answers straight away (a
  follow-up that builds on what was already said), the answer is a plain chat reply: no "Not from your files" label, and
  the writer is told not to mention sources. The label and note appear only when a search really ran and matched nothing,
  and even then the writer is told not to claim that if the earlier answer in the conversation came from the files.

## Update 46: design foundation
- `styles/tokens.css` is the single source of design values: surfaces, one pine-green accent, spacing, type, radius,
  elevation, motion (all durations go to 0 under reduced motion). Feature CSS should use these and add no one-off values.
- Native font stacks (Segoe UI Variable on Windows, SF on Mac); no font package to install.
- Sidebar: brand mark, a search bar showing Ctrl K, clearer section labels. Page entrance fade, row hover lift, dialog/menu/
  toast/panel motion at 120 to 260 ms. The AI panel slides in; the locked source chip shows a lock.

## Update 47: library, readers, states
- New shared `EmptyState` (icon, title, one line, one action) and `Skeleton` in `core/ui/EmptyState.tsx`. Used for an empty
  library, folder, trash and tag, and while an item or the PDF reader loads; an item that fails to open shows a message with
  a way back instead of a blank page.
- Readers, notes, search palette, tags and settings now use the radius, shadow and motion tokens: soft elevation on cards, a
  blurred backdrop and pop-in for the palette and menus, sticky PDF toolbar, tabular numbers for line numbers and stamps.

## Update 48: the AI panel
- Empty chat: a heading naming the open file and three starter questions that fit its kind (video, PDF, code, text, playlist).
- Composer: a rounded box that grows with the text (up to 160 px), a round send button, a stop button while an answer is
  being written, and a one-line key hint.
- The AI's steps show as a timeline while it works and fold into one pill afterwards. Pictures, charts and quizzes sit in
  raised cards. A copy button on each answer says "Copied".

## Update 49: study-notebook theme
- Dotted-paper background on the main area (`--dot`), and a set of hand-drawn line doodles in `core/ui/Doodles.tsx`
  (book, pencil, atom, graph, bulb, folder, bin, tag, upload, spark), drawn in `--doodle` with `--doodle-accent` on one
  detail. They are decorative and hidden from screen readers.
- Recent opens with a greeting banner (time of day, hand-drawn underline, a row of doodles). Empty states use a doodle that
  floats gently (stopped by reduced motion). The sidebar shows a small doodle pair when the window is tall enough.
- File-type badges (PDF, video, audio, image, code/text) have their own quiet tints in light and dark.

## Update 50: logo, themes, icons, more doodles
- New logo (`core/ui/Logo.tsx`, `public/favicon.svg`): an open book with a spark on a pine tile. The app icons in
  `src-tauri/icons` (png sizes, `icon.ico`, `icon.icns`) were regenerated from it.
- A strip along the top of every page (`app/TopBar.tsx`) holds the theme menu at the right (and the sidebar/search buttons
  when the sidebar is hidden). Themes: match my computer, light, dark, sepia, midnight. `data-theme` stays light or dark
  (so diagrams and the editor keep working); sepia and midnight add `data-palette` on top. Settings lists the same five.
- Dark was reworked (deeper surfaces, brighter accent, soft glow); midnight and sepia are palettes in `tokens.css`.
- Sidebar rows have icons; the Trash row has the trash can. Page headers (folder, tag, settings), the notes empty state and
  the AI panel's empty state carry doodles. The hero underline follows the theme colour.

## Update 51: contrast, comfort, layout
- Contrast audit (WCAG AA 4.5:1 for text) across light, dark, sepia and midnight; the `--faint` colour failed in all four and
  was adjusted. Re-run the check whenever tokens change.
- PDF pages are dimmed a little in dark themes and warmed in sepia so a white page doesn't glare.
- Files can be shown as rows or cards (toggle on Recent, folders and tags; remembered).
- The AI panel can be dragged wider or narrower by its left edge (double-click resets); the width is remembered.
- Press ? for the keyboard shortcuts.

## Update 52: pages, marked-up downloads, sepia
- Pages: a Markdown file written in the app. "New page" (folder header, empty folder, Ctrl+Shift+N) offers templates (blank,
  lecture notes, reading notes, problem set, study plan). Any `.md` item opens in the page editor (files over 1.5 MB stay
  read-only). Core: `library/pages.rs` (`create`, `read`, `save`, `duplicate`); saving stores the text as a new vault file,
  re-indexes it for search and the AI, and removes the replaced version unless another item shares it.
- Editor (`features/pages/`): the file is a list of blocks (`blocks.ts`); the block being edited shows raw Markdown, the rest
  are rendered. "/" menu (headings, lists, to-do, toggle, quote, callouts, code, equation, Mermaid diagram, table, divider,
  link to a file), `[[` links to any library file (`[title](#item/ID)`), formatting strip, Ctrl+B/I/E, Ctrl+Shift+H/X,
  Tab to indent, Ctrl+Shift+Up/Down to move a block, Ctrl+Enter to leave a code block, block menu (turn into, duplicate,
  move, delete) with undo, Contents list, Markdown source view, serif/sans and width choices, autosave (700 ms, and on leave).
  Drag-and-drop is not used: Tauri's file-drop handler disables HTML5 drag on Windows.
- Export: Markdown, a self-contained web page (diagrams drawn in, formulas as MathML), a PDF with real text (jsPDF; Greek and
  symbols outside Western European are written as letters, formulas show their LaTeX), and copy as Markdown.
- PDF reader: Download menu: a copy with highlights, pen strokes and typed text drawn in (`pdf/annotatedPdf.ts`, pdf-lib;
  correct on rotated pages; comments become sticky notes), the same plus a page listing comments and notes, the unchanged
  original, or highlights and notes as Markdown. Password-protected PDFs get a clear message. Other files get "Save a copy".
- Sepia is the default theme for installs that have not chosen one (`DEFAULT_THEME`; `index.html` starts in sepia too).
- Folders and tags have a sort menu (newest added, recently edited, name, type).

## Update 54 (interface tidy-up)
- One "New" menu in every folder (page, files, YouTube link, subfolder); the "⋯" menu holds only folder actions (rename, color, move, trash).
- Subfolder rows and sidebar folders have the same "⋯" menu (`FolderMenu`), so any folder can be renamed, recolored, moved or trashed where you see it.
- Every opened file (page, PDF, playlist, video, other) has `ItemMenu`: move to folder, move to trash. Pages add Duplicate; other files add Save a copy.
- Menus: SVG dots, icons, dividers, Escape to close. No action appears twice in one place.
- Page templates: lecture, reading, concept, problem set, revision sheet, study plan, weekly review; optional "how to use this page" tip; `{date}` filled in; writing tips in the New page dialog.

## Update 55
- New page: only a blank page, with an optional one-line syntax reminder and a "Syntax you can type" list. The `/` menu shows the Markdown shortcut next to each block.
- PDF Download menu: only "With my edits" (highlights, drawings, text, comments as sticky notes) and "Original, unchanged".
- YouTube playlists: choosing which videos to add on import (`VideoPicker`); videos left out are stored in `playlist_skipped` (migration 0020).
- "Check for new videos" asks YouTube, then offers only videos that are not in the playlist and were not left out or removed. "Choose videos…" (⋯ menu) also lists the left-out ones. Removing a video sends it to the Trash and keeps it out of future "new" lists; choosing it again restores it with its progress and notes.

## Update 57
- Agent: repeated "read around" steps on the same part of a file are skipped; empty results read "Nothing more there". Sources given to the model now say "From your file ..." or "From the web ... (site)", and the tutor prompt keeps the two apart.
- AI default is NVIDIA NIM when nothing is chosen (OpenRouter if it alone has a key). Settings: provider tiles with key status, model, and an "Scanned pages and test" section. The Ask panel has a provider switch.
- Settings regrouped: AI answers, Search and services, Appearance, Your data. Favicon link added.

## Update 59
- A busy or down model server (502/503/504) and rate limits are retried up to four times; the Ask panel now says so ("The model is busy (503). Trying again in 4 s…"). After a failed picture read the agent stops asking to look at pages and answers from the text it has.
- A stopped answer is marked "stopped" instead of "not from your files". The last answer has a "Try again" button that replaces it; it also explains when a step failed or the answer was stopped.

## Update 60
- Reading a page picture falls back to the other suggested picture-reading models of the same provider when the chosen one is busy or down (it is skipped for five minutes afterwards); the step says which model read the page.
- Web pages with nothing relevant on them are a "skipped" step, not a failure. The note under an answer names the step that really failed.

## Update 61
- Any model call that meets a busy or down server (502/503/504, rate limit) tries one other model for that call only: another suggested model of the same provider (never the other provider). The first model gets two quick tries, the last waits patiently. A model found down is tried last for five minutes, so later steps of the same answer don't wait again.
- The agent may add up to two independent actions ("also") to a turn, which saves a round trip to the model; two file actions in a row that find nothing new end the research; the planner is told to look at page pictures only for scans or figures.
- Each step shows how long it took (steps under a second are left out).
