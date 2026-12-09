How we ship:
- kanban defines desired changes
- start by planning vertical slices, then define the DAG to allow concurrent progress
- implement each vertical slice in its dedicated worktree
- run an independant adversarial review then fix "critical" and "high" items, until there is an adversarial review without "critical" or "high" item
- integrate on main (real continuous integration)
