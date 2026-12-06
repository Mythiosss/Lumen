# README translations

Lumen's [README](../../README.md) is written in English. Translations are contributed by the community through pull requests; the maintainer does not translate it. This page explains how to contribute one and tracks which translations exist.

Only the README is translated. The rest of the documentation and the app's interface are English only.

## Progress

| Language | Locale | Status | Translation |
|---|---|---|---|
| English | `en` | Source | [README.md](../../README.md) (canonical) |
| Indonesian | `id` | Not started | Community needed |
| Japanese | `ja` | Not started | Community needed |
| Simplified Chinese | `zh-CN` | Not started | Community needed |
| Traditional Chinese | `zh-TW` | Not started | Community needed |
| Korean | `ko` | Not started | Community needed |
| French | `fr` | Not started | Community needed |
| German | `de` | Not started | Community needed |
| Spanish | `es` | Not started | Community needed |
| Brazilian Portuguese | `pt-BR` | Not started | Community needed |
| Russian | `ru` | Not started | Community needed |
| Arabic | `ar` | Not started | Community needed |

This is a starting list, not a promise that every language will be available. Another language is welcome too: add a row for it in your pull request.

**Statuses**

| Status | Meaning |
|---|---|
| Source | The canonical English README. |
| Not started | No translation has been submitted. |
| In progress | A contributor has opened a pull request for it. Link the pull request in the Translation column. |
| In review | The translation is complete and waiting for review. |
| Available | Merged. Link the file in the Translation column. |
| Needs update | The English README changed after the translation's source commit, so the translation may be out of date. |

Maintainers update this table when a translation pull request is opened, merged or falls behind.

## Contributing a translation

1. **Check the table above** and search the [open pull requests](https://github.com/Mythiosss/Lumen/pulls) for your language, so two people don't translate the same file. If someone is already working on it, offer to review instead.
2. **Fork the repository and create a branch**, for example `docs/readme-ja`.
3. **Translate `README.md` into a new file named `README.<locale>.md`** in the repository root, for example `README.ja.md` or `README.pt-BR.md`. Don't change `README.md` itself.
4. **Add the source line** as the first line of your file (see [Keeping translations up to date](#keeping-translations-up-to-date)).
5. **Keep the structure and every technical detail**: Markdown formatting, headings, links, images, badges, tables and code blocks. Don't translate product names (Lumen, Lintel, provider names), commands, code, file paths, setting names shown in the app, API identifiers or environment variables. Links to other documentation can keep pointing to the English pages.
6. **Say no more and no less than the English README.** Don't add features, promises or recommendations, and don't remove warnings or limitations, such as unsigned installers or platform status.
7. **Update the table on this page** in the same pull request: set your language to "In review" (or "In progress" for a partial translation) and link your file.
8. **Open a pull request** whose title names the language and locale, for example "Add Japanese README (ja)". Say whether the translation is complete or partial, and whether a native speaker has reviewed it. The code checks in the pull request template don't apply to a translation; write "Documentation only" under Tests.
9. **Respond to review feedback.** If you can, keep the translation in sync when the English README changes later.

Machine translation is not forbidden, but you must review and correct the result yourself so it is accurate and reads naturally. Don't submit unreviewed machine-generated translations.

## Quality requirements

- The English `README.md` is always the source of truth. If a translation and the English README disagree, the English README is correct.
- Keep the original meaning and technical accuracy. Small changes to word order or phrasing for natural reading are fine; changes to content are not.
- Keep the same sections in the same order unless a small adjustment clearly helps readers of that language.
- Every link, image and badge must still work.
- Use natural, current language for the locale. Translate only into a language you read and write comfortably.
- A review by a second speaker of the language is welcome but not required.

## Keeping translations up to date

Each translated README starts with a comment naming the English commit it was translated from:

```markdown
<!-- Translation source: README.md | Source commit: <commit-sha> -->
```

Use the full SHA of the latest commit that changed `README.md` when you started, which `git log -1 --format=%H -- README.md` prints. If you can't determine it, write `unknown` and the reviewer will fill it in.

When the English README changes, a maintainer compares each translation against the new English text and marks any translation that no longer matches as "Needs update" in the table. To see what changed since a translation's source commit:

```powershell
git diff <commit-sha> HEAD -- README.md
```

Anyone can then update the translation and its source line in a new pull request.
