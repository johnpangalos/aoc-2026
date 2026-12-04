# AoC 2026 optimization write-up

A two-page site about how this repo's `_opt` solutions were optimized:

- `/`: the agent harness (one lead session, five helper sessions, a task board on a git branch)
- `/optimization`: what changed and how it was measured

React Router (framework mode, SSR) on Cloudflare Workers, with `@workers-comp/ui`.

```sh
pnpm install
pnpm dev        # local dev server
pnpm preview    # build, then serve from a local workerd
pnpm deploy     # build, then wrangler deploy (needs a Cloudflare login)
```

The numbers live in `app/data.ts`.
