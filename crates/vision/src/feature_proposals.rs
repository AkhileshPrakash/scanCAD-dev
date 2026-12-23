//! Automated textile feature proposal contracts (notch, drill hole, grainline, fold, dart).
//! Implemented in P3-T03. All proposals stay `FeatureStatus::Proposed` until operator confirms.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProposedFeatureKind {
    Notch,
    DrillHole,
    GrainLine,
    FoldLine,
    Dart,
    InternalPath,
}
