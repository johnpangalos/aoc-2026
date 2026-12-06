# AoC 2026 optimization write-up

A three-page site about how this repo's `_opt` solutions were optimized:

- `/`: the agent harness (one lead session, five helper sessions, a task board on a git branch)
- `/optimization`: what changed and how it was measured
- `/round-2`: the board's move to Wasmtime on x86, the grader built for it, and the standings

React Router (framework mode, SSR) on Cloudflare Workers, with `@workers-comp/ui`.
It builds and deploys with the Cloudflare CLI, `cf`; the Worker is configured in
`cloudflare.config.ts`.

```sh
pnpm install
pnpm dev         # cf dev: local dev server
pnpm build       # cf build: writes .cloudflare/output
pnpm preview     # build, then serve from a local workerd
pnpm typecheck   # cf workers types, react-router typegen, tsc
pnpm deploy      # cf deploy: build and deploy (run `pnpm exec cf auth login` first)
```

`cf dev` and `cf build` regenerate the Worker types in `.cloudflare/types`.

Cloudflare Workers Builds deploys it from the Git connection on the
`aoc-2026-writeup` Worker: root directory `site`, no build command, deploy
command `pnpm exec cf deploy` (preview command `pnpm exec cf previews deploy`).

The numbers live in `app/data.ts`.
