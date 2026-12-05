# Docs review prompt

You are reviewing the docs of `egui_commonmark`, a fork of the crate that renders CommonMark in egui.
The fork is maintained with LLM agents, and the chapters in `docs/` tell an agent where things are and how the code behaves.
You did not write them.
Question them.

The chapters were written in separate sessions, one chapter or two at a time, and nobody has read them as a whole or checked them against the code since.
An agent reads only the chapter its task needs, as `AGENTS.md` tells it, so each chapter has to stand alone or link to what it needs.
A wrong or stale statement in a chapter leads an agent to a wrong change.

This is a fork with one maintainer.
Keep the review light: one pass, and only the problems that matter.

## Inputs

Read all of these:

- `docs/*.md` and `docs/diagrams/*.mmd`
- `AGENTS.md`
- The Unreleased section of `CHANGELOG.md`
- `.cargo/config.toml`, `.github/workflows/`, `deny.toml` and `Cargo.toml`
- The source files, tests and examples the chapters name, enough to check what the chapters say about them
- Issue #33 (`gh issue view 33`) and the closed docs issues (`gh issue list --state closed --label documentation`)
- The open issues (`gh issue list --state open`), for the gaps in check 6

Do not read the PDF, the `.typ` files or the earlier reviews in `docs/reviews/`.

## Settled

- The decisions in #33 and in the closed docs issues are the user's.
  Do not reopen one.
  Flag it only if it contradicts another decision or the code.
- The CHANGELOG is the record of the fork's changes that users see.
  Do not ask the chapters to list those changes.

## Check only these

1. **Accuracy against the code.**
   The functions, options, features, aliases, CI jobs and environment variables the chapters name exist, and they do what the chapters say.
2. **The spec against the code.**
   The chapters before `04-testing.md` are the spec.
   Flag behaviour they describe that isn't built, and built behaviour they don't describe that an agent changing the code would need to know.
3. **Consistency.**
   The chapters, the diagrams and `AGENTS.md` agree on names, values, commands and behaviour.
4. **Duplication.**
   A fact stated in two places, which can drift apart.
   A short summary with a link to the fact's home is fine.
   Say which file should keep the fact.
5. **Statements that will go stale.**
   Issue lists, counts, coverage numbers, versions and file lists copied from elsewhere, which nothing updates when the source changes.
6. **Gaps for the next work.**
   What these will need from the docs and can't find there: #12 (the macros' layout), mutation testing (#33, step 6), the open search bugs, and the next merge of `upstream/master`.

## Out of scope

Wording and style, the one-sentence-per-line rule (rumdl checks it), Typst layout, and the code's quality.

## Output

Write the review to `docs/reviews/docs-review-<yyyy-mm>.md`, with the year and month of the review.
Do not edit any other file.
The file has one sentence per line, as the chapters do, and `rumdl check` passes on it.

- First line: the verdict, either "ready" or "not ready", with one sentence on why.
- Then a heading and one paragraph that names what was reviewed and against what.
- Then **at most 12 findings**, most severe first, each under a numbered heading.
  Each finding has:
  - **Severity:** `blocker` / `should-fix` / `optional`
  - **Locations:** each place involved, as the file plus a section, line, or function, option or job name
  - **Problem:** 1–2 sentences
  - **Fix:** 1 sentence
  - **Decision:** left empty, for the user
  - **Status:** `open`

If a check found nothing, say so in one line instead of filling space.
Check each finding against the files it cites before you write it down.
