//! Reversible edit commands for undo/redo history in the desktop CAD editor.

use crate::model::{
    BoundaryRole, FeatureStatus, PatternPiece, Project, SeamAllowanceEdge, WorkflowState,
};

#[derive(Debug, Clone)]
pub enum EditCommand {
    ReplacePiece {
        before: Box<PatternPiece>,
        after: Box<PatternPiece>,
    },
    AddPiece {
        piece: Box<PatternPiece>,
    },
    RemovePiece {
        index: usize,
        piece: Box<PatternPiece>,
    },
    SetBoundaryRole {
        piece_id: String,
        before: BoundaryRole,
        after: BoundaryRole,
    },
    SetEdgeSeamAllowance {
        piece_id: String,
        before: Vec<SeamAllowanceEdge>,
        after: Vec<SeamAllowanceEdge>,
    },
}

fn invalidate_export_review(project: &mut Project) {
    if matches!(
        project.workflow_state,
        WorkflowState::Reviewed | WorkflowState::ExportValidated | WorkflowState::Exported
    ) {
        project.workflow_state = WorkflowState::Editing;
    }
}

impl EditCommand {
    pub fn apply(&self, project: &mut Project) -> bool {
        match self {
            EditCommand::ReplacePiece { after, .. } => {
                if let Some(slot) = project.pieces.iter_mut().find(|p| p.id == after.id) {
                    *slot = (**after).clone();
                    slot.review_state = FeatureStatus::Proposed;
                    project.revision += 1;
                    invalidate_export_review(project);
                    return true;
                }
                false
            }
            EditCommand::AddPiece { piece } => {
                if project.pieces.iter().any(|p| p.id == piece.id) {
                    return false;
                }
                project.pieces.push((**piece).clone());
                project.revision += 1;
                invalidate_export_review(project);
                true
            }
            EditCommand::RemovePiece { piece, .. } => {
                if let Some(idx) = project.pieces.iter().position(|p| p.id == piece.id) {
                    project.pieces.remove(idx);
                    project.revision += 1;
                    invalidate_export_review(project);
                    return true;
                }
                false
            }
            EditCommand::SetBoundaryRole {
                piece_id, after, ..
            } => {
                if let Some(slot) = project.pieces.iter_mut().find(|p| p.id == *piece_id) {
                    slot.boundary_role = *after;
                    slot.review_state = FeatureStatus::Proposed;
                    project.revision += 1;
                    invalidate_export_review(project);
                    return true;
                }
                false
            }
            EditCommand::SetEdgeSeamAllowance {
                piece_id, after, ..
            } => {
                if let Some(slot) = project.pieces.iter_mut().find(|p| p.id == *piece_id) {
                    slot.edge_seam_allowances = after.clone();
                    slot.review_state = FeatureStatus::Proposed;
                    project.revision += 1;
                    invalidate_export_review(project);
                    return true;
                }
                false
            }
        }
    }

    pub fn revert(&self, project: &mut Project) -> bool {
        match self {
            EditCommand::ReplacePiece { before, .. } => {
                if let Some(slot) = project.pieces.iter_mut().find(|p| p.id == before.id) {
                    *slot = (**before).clone();
                    project.revision += 1;
                    invalidate_export_review(project);
                    return true;
                }
                false
            }
            EditCommand::AddPiece { piece } => {
                if let Some(idx) = project.pieces.iter().position(|p| p.id == piece.id) {
                    project.pieces.remove(idx);
                    project.revision += 1;
                    invalidate_export_review(project);
                    return true;
                }
                false
            }
            EditCommand::RemovePiece { index, piece } => {
                let insert_at = (*index).min(project.pieces.len());
                project.pieces.insert(insert_at, (**piece).clone());
                project.revision += 1;
                invalidate_export_review(project);
                true
            }
            EditCommand::SetBoundaryRole {
                piece_id, before, ..
            } => {
                if let Some(slot) = project.pieces.iter_mut().find(|p| p.id == *piece_id) {
                    slot.boundary_role = *before;
                    project.revision += 1;
                    invalidate_export_review(project);
                    return true;
                }
                false
            }
            EditCommand::SetEdgeSeamAllowance {
                piece_id, before, ..
            } => {
                if let Some(slot) = project.pieces.iter_mut().find(|p| p.id == *piece_id) {
                    slot.edge_seam_allowances = before.clone();
                    project.revision += 1;
                    invalidate_export_review(project);
                    return true;
                }
                false
            }
        }
    }
}

#[derive(Debug, Default)]
pub struct CommandHistory {
    undo_stack: Vec<EditCommand>,
    redo_stack: Vec<EditCommand>,
    max_depth: usize,
}

impl CommandHistory {
    pub fn new(max_depth: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_depth: max_depth.max(1),
        }
    }

    pub fn execute(&mut self, cmd: EditCommand, project: &mut Project) -> bool {
        if cmd.apply(project) {
            if self.undo_stack.len() >= self.max_depth {
                self.undo_stack.remove(0);
            }
            self.undo_stack.push(cmd);
            self.redo_stack.clear();
            true
        } else {
            false
        }
    }

    pub fn undo(&mut self, project: &mut Project) -> bool {
        if let Some(cmd) = self.undo_stack.pop() {
            if cmd.revert(project) {
                self.redo_stack.push(cmd);
                return true;
            }
        }
        false
    }

    pub fn redo(&mut self, project: &mut Project) -> bool {
        if let Some(cmd) = self.redo_stack.pop() {
            if cmd.apply(project) {
                self.undo_stack.push(cmd);
                return true;
            }
        }
        false
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;
    use crate::units::WorldPointMm;

    fn test_piece(id: &str) -> PatternPiece {
        let pts = [
            WorldPointMm::new(0.0, 0.0).expect("ok"),
            WorldPointMm::new(50.0, 0.0).expect("ok"),
            WorldPointMm::new(50.0, 50.0).expect("ok"),
            WorldPointMm::new(0.0, 50.0).expect("ok"),
        ];
        PatternPiece {
            id: id.into(),
            source_id: None,
            transform_id: None,
            name: id.to_uppercase(),
            style_code: String::new(),
            size: "M".into(),
            quantity: 1,
            material: String::new(),
            side: PieceSide::Unspecified,
            on_fold: false,
            fold_edge_index: None,
            boundary_role: BoundaryRole::Unknown,
            raw_contour: pts.to_vec(),
            cut_boundary: ContourPath::from_polyline(&pts, true),
            sew_boundary: None,
            edge_seam_allowances: Vec::new(),
            holes: Vec::new(),
            internal_lines: Vec::new(),
            notches: Vec::new(),
            drill_points: Vec::new(),
            grain_line: None,
            evidence: EvidenceSource::Manual,
            provenance_note: String::new(),
            operator_notes: String::new(),
            review_state: FeatureStatus::Confirmed,
        }
    }

    #[test]
    fn bounded_history_and_review_invalidation_work() {
        let mut proj = Project::new("p", "T");
        proj.workflow_state = WorkflowState::ExportValidated;
        let mut hist = CommandHistory::new(2);
        assert!(hist.execute(
            EditCommand::AddPiece {
                piece: Box::new(test_piece("a"))
            },
            &mut proj
        ));
        assert_eq!(proj.workflow_state, WorkflowState::Editing);
        assert!(hist.execute(
            EditCommand::AddPiece {
                piece: Box::new(test_piece("b"))
            },
            &mut proj
        ));
        assert!(hist.execute(
            EditCommand::AddPiece {
                piece: Box::new(test_piece("c"))
            },
            &mut proj
        ));
        assert_eq!(hist.undo_len(), 2);
        assert!(hist.undo(&mut proj));
        assert_eq!(proj.pieces.len(), 2);
        assert!(hist.redo(&mut proj));
        assert_eq!(proj.pieces.len(), 3);
    }
}
