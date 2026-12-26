# Agent instructions for docs

| Folder      | Holds                                     | File name                   | On change                     |
| ----------- | ----------------------------------------- | --------------------------- | ----------------------------- |
| `adrs/`     | Why we decided something, as of that date | `YYYY-MM-DD-short-title.md` | Leave it, and write a new one |
| `runbooks/` | How to do one operation today             | `short-title.md`            | Edit it in place              |

Start from the folder's `TEMPLATE.md`. Write titles in lowercase, with words
separated by hyphens. When you rename or move a doc, update the links to it.
`README.md` is not an index of docs.

## ADRs

The PR description is enough for most changes. Write an ADR only if someone might
later undo the decision without knowing why it was made: it is costly to
reverse, affects more than one part of the repo, or rejects the obvious option.

- Add it in the pull request that makes the change.
- The date is ISO 8601 and records when the file was created.
- Merging accepts it, so it has no status. After that, only fix links and typos.
  To change a decision, write a new ADR and add `Superseded by` with a link to it
  under the old one's title.

## Runbooks

A pull request that changes how an operation works updates its runbook too.
Delete outdated detail instead of annotating it. Say when a runbook hasn't been
tried.
