# aurora-ui (vendored)

Copied from the aurora-ui kit (`shared/`, `feedback/`, `theme/`): the busy roundel,
hazard panels, empty state, error boundary, theme atoms and toggle, and the OKLCH
token sheet. Files are kept as copied and excluded from the formatter and linter;
the local changes are `shared/ui/button.tsx`, which re-exports this app's shadcn
Button so the kit needs no second primitive library, `shared/lib/cn.ts`, which
re-exports `cn` from the `cn` package so the kit needs no second class-merging
library, and the storage prefix and removal of the unused colour-scheme alias
of `themeAtom` in `shared/atoms/theme.ts`.
