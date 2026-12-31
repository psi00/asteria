# Bot behaviour research

How 24.30 SpectraBots should play so that a match reads like a lobby of real Fortnite players, and
the work that follows from it. Behaviour only: no hidden stat, damage, vision or aim bonuses, and no
change to difficulty tiers (they stay behaviour/frequency knobs).

- `research.md` — Fortnite mechanics and how competent humans actually play them, with sources.
- `gap-analysis.md` — what the bot stack already does, what is broken, and what is missing.
- `plan.md` — phased work, balance guardrails, telemetry and acceptance checks.

Source caveat: the web results are community guides, not Epic documentation, and some are content-farmed
or focus on newer seasons. Treat them as behavioural heuristics. Verify concrete 24.30 numbers (glider
auto-deploy height, material caps, edit piece classes, wall HP, harvest yields) against the build or the
host log before hardcoding them.

The planning docs are kept current with the PR series that implements them (see the status table at the
end of `plan.md`); the raw notes are not rewritten once a phase lands.
