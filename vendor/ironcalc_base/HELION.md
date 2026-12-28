# IronCalc Base 0.9.1

Source from [crates.io](https://crates.io/crates/ironcalc_base/0.9.1), with the upstream license files and third-party notices included. The Cargo patch keeps imports and interactive calculations on the same engine.

Helion uses the lower midpoint for approximate text VLOOKUP and HLOOKUP probes. Other search paths retain the upstream midpoint. Unsorted tables still have no reliable approximate lookup semantics. Use sorted keys or exact matching for new workbooks.

The lexer recognizes a deleted reference after a sheet qualifier. The build script reports a stable engine version independently of the host Git repository.
