//! How much DWARF debug information a build writes (CLI-34, ADR-0168).

/// The level of debug information, as `-C debuginfo` gives it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DebugInfo {
    /// None, the level without `-g`: `-C debuginfo=0`.
    #[default]
    None,
    /// Each function and the Python line of each instruction: `-C debuginfo=1`.
    LineTables,
    /// The line tables and each local variable under its Python name: `-g`, or
    /// `-C debuginfo=2`.
    Full,
}
