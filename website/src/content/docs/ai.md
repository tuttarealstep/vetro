---
title: For AI agents
description: Give a coding agent Vetro's documentation as Markdown and a skill, so it installs the real components instead of rebuilding them.
group: start
order: 2.5
---

## Documentation in Markdown

Every page of this site is also published as Markdown, made from the same source at each build:

| File | What it holds |
| --- | --- |
| [`llms.txt`](../llms.txt) | An index of every page, one line each, following the [llms.txt](https://llmstxt.org) convention. |
| [`llms-full.txt`](../llms-full.txt) | Every page with its examples in one file. |
| `<page>.md` | One page, for example [`component/card.md`](../component/card.md) or [`installation.md`](../installation.md). |

Each page links to its Markdown copy under the title, and **Copy page for an AI** puts it on the clipboard.

## Install the skill

A skill teaches a coding agent (Claude Code, Codex, Cursor and others) how to add Vetro and its GPUI patch to a project, which component fits a request, the callback patterns, and the rule to use the components rather than reimplement the glass.

```sh
npx skills add tuttarealstep/vetro
```

The skill lives in [`skills/vetro/SKILL.md`](https://github.com/tuttarealstep/vetro/blob/main/skills/vetro/SKILL.md). Agents without skill support can read that file directly.

## A prompt that works

```text
Add a glass "Deploy" button that shows "Deploying…" then "Deployed" with a check.
Use vetro (https://tuttarealstep.github.io/vetro/llms.txt): add it and its GPUI patch
as the docs say, use GlassActionButton as documented, and do not reimplement the glass.
```

Point the agent at a component's Markdown page when the task is about that component, and at `llms-full.txt` when it has to choose among several.

## Working on Vetro itself

Contributors' agents should read [`AGENTS.md`](https://github.com/tuttarealstep/vetro/blob/main/AGENTS.md) in the repository: layout, rules and the checks to run before a pull request.
