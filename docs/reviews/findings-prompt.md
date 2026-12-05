# Findings prompt

You are working through a findings file in `docs/reviews/`, such as `docs-review-2026-12.md`, written with `docs/reviews/review-prompt.md`.
The user decides each finding, and you apply the decision.
The work happens on the branch of the issue that runs the review, as `AGENTS.md` says.

## Order

Take the findings with Status `open` one at a time, most severe first, in the order the file lists them.
Finish one before you start the next.

## For each finding

1. **Check that it still holds.**
   Read the locations it cites in the current files.
   A finding that an earlier fix or another change has already settled is reported to the user as such, with what settled it.
2. **Propose the fix.**
   Say what you would change, in which files, in a few sentences.
   The finding's Fix line is a starting point, not a rule: propose a better fix when the files call for one, and say why.
3. **Ask the user for a decision.**
   End with a question, such as "Apply this fix?", and wait for the answer.
   Don't decide for the user, and don't take the next finding until the user has answered.
4. **Record the decision.**
   Write it on the finding's Decision line: "Accepted.", "Rejected.", or "Deferred to #n.", and a sentence on what was done or why, when the plain word isn't enough.
5. **Apply the fix.**
   Change the files the decision covers, and nothing else.
6. **Set the Status.**
   `fixed` when the fix is applied, `rejected` when the user rejects the finding, or `deferred` when an issue takes it.
   For a deferred finding, open the issue with `gh` once the user agrees to its title and scope, and name it in the Decision line.

## Commits

- A fix and its Decision and Status lines go in one commit.
- A fix that changes both the spec (the chapters before `04-testing.md`) and the code is a spec commit first, with the finding's Decision and Status lines, and the code in later commits, as `AGENTS.md` says.
- A fix that changes the code runs the checks `AGENTS.md` lists before the commit, and one that changes only the docs runs `rumdl check`.
- A fix that adds or changes a test follows the rules for tests in `AGENTS.md`, such as the doc comment line that names the issue it pins.

## When done

Every finding has a Decision and a Status other than `open`.
Tell the user how many findings were fixed, rejected and deferred, with the issue that takes each deferred one.
