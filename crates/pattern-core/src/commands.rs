//! Reversible edit commands for undo/redo history in the desktop CAD editor.

use crate::model::{BoundaryRole, PatternPiece, Project};

#[derive(Debug, Clone)]
pub enum EditCommand {
    ReplacePiece {
        before: Box<PatternPiece>,
        after: Box<PatternPiece>,
    },
    SetBoundaryRole {
        piece_id: String,
        before: BoundaryRole,
        after: BoundaryRole,
    },
}

impl EditCommand {
    pub fn apply(&self, project: &mut Project) -> bool {
        match self {
            EditCommand::ReplacePiece { after, .. } => {
                if let Some(slot) = project.pieces.iter_mut().find(|p| p.id == after.id) {
                    *slot = (**after).clone();
                    project.revision += 1;
                    return true;
                }
                false
            }
            EditCommand::SetBoundaryRole {
                piece_id, after, ..
            } => {
                if let Some(slot) = project.pieces.iter_mut().find(|p| p.id == *piece_id) {
                    slot.boundary_role = *after;
                    project.revision += 1;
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
                    return true;
                }
                false
            }
            EditCommand::SetBoundaryRole {
                piece_id, before, ..
            } => {
                if let Some(slot) = project.pieces.iter_mut().find(|p| p.id == *piece_id) {
                    slot.boundary_role = *before;
                    project.revision += 1;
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
}
