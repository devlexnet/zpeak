# Performance budget

"Fast and snappy" is a core requirement, so it is pinned to testable numbers rather than left to taste: Hotkey → Picker visible < 50 ms; Hotkey → first Read Aloud audio < 300 ms (synthesis streams sentence by sentence); Hotkey → first streamed word in the Result Panel < 1 s with a Cloud Model Provider; idle memory < 80 MB, with Voice models loaded lazily. Changes that break these budgets need a deliberate decision, not a silent regression.
