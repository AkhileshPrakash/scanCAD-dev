//! Multi-project workspace controller with lazy RAM eviction for inactive tabs,
//! independent undo/redo & autosave state, Guided/Advanced mode, and dockable layout prefs.

use std::path::PathBuf;

use scancad_pattern_core::{CommandHistory, Project, SessionPreferences};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenView {
    HomeLibrary,
    CameraImport,
    CalibrationWizard,
    DigitizeSegment,
    CadWorkspace,
    GradingWorkspace,
    MeasurementsCompare,
    ExportQcGate,
    RecoveryDiagnostics,
    SettingsShortcuts,
    MobileCapture,
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuidedStep {
    Capture = 0,
    Calibrate = 1,
    Detect = 2,
    Edit = 3,
    Export = 4,
}

#[derive(Debug)]
pub struct ProjectTab {
    pub id: String,
    pub folder: Option<PathBuf>,
    pub project: Project,
    pub history: CommandHistory,
    pub active_piece_id: Option<String>,
    pub dirty: bool,
    /// Resident full-res decoded RGB image buffer (ALWAYS evicted when tab becomes inactive!).
    pub active_full_res_bytes: Option<Vec<u8>>,
    /// Bounded thumbnail bytes retained for fast switching.
    pub thumbnail_bytes: Vec<u8>,
}

impl ProjectTab {
    pub fn new(id: impl Into<String>, project: Project, max_undo_depth: usize) -> Self {
        let active_piece_id = project.pieces.first().map(|p| p.id.clone());
        Self {
            id: id.into(),
            folder: None,
            project,
            history: CommandHistory::new(max_undo_depth),
            active_piece_id,
            dirty: false,
            active_full_res_bytes: None,
            thumbnail_bytes: Vec::new(),
        }
    }

    /// Evicts heavy decoded image memory when this tab is inactive.
    pub fn dehydrate_inactive(&mut self, max_thumb_bytes: usize) {
        self.active_full_res_bytes = None;
        if self.thumbnail_bytes.len() > max_thumb_bytes {
            self.thumbnail_bytes.clear();
            self.thumbnail_bytes.shrink_to_fit();
        }
    }

    pub fn estimated_image_ram_bytes(&self) -> usize {
        self.active_full_res_bytes.as_ref().map_or(0, Vec::len) + self.thumbnail_bytes.len()
    }
}

/// Top-level native desktop workspace state (framework-independent for full unit testability).
#[derive(Debug)]
pub struct WorkspaceState {
    pub active_screen: ScreenView,
    pub guided_step: GuidedStep,
    pub preferences: SessionPreferences,
    pub tabs: Vec<ProjectTab>,
    pub active_tab_index: Option<usize>,
    pub active_piece_id: Option<String>,
    pub library_search_query: String,
}

impl Default for WorkspaceState {
    fn default() -> Self {
        Self {
            active_screen: ScreenView::HomeLibrary,
            guided_step: GuidedStep::Capture,
            preferences: SessionPreferences::default(),
            tabs: Vec::new(),
            active_tab_index: None,
            active_piece_id: None,
            library_search_query: String::new(),
        }
    }
}

impl WorkspaceState {
    pub fn open_tab(&mut self, id: impl Into<String>, project: Project) -> usize {
        let tab = ProjectTab::new(id, project, self.preferences.max_undo_depth);
        let idx = self.tabs.len();
        self.tabs.push(tab);
        self.switch_tab(idx);
        idx
    }

    /// Switches to `index`, automatically dehydrating decoded full-res images in all inactive tabs.
    pub fn switch_tab(&mut self, index: usize) -> bool {
        if index >= self.tabs.len() {
            return false;
        }
        let max_thumb = self.preferences.max_inactive_tab_thumb_bytes;
        for (i, tab) in self.tabs.iter_mut().enumerate() {
            if i != index {
                tab.dehydrate_inactive(max_thumb);
            }
        }
        self.active_tab_index = Some(index);
        self.active_piece_id = self.tabs[index].active_piece_id.clone();
        true
    }

    pub fn active_tab(&self) -> Option<&ProjectTab> {
        self.active_tab_index.and_then(|i| self.tabs.get(i))
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut ProjectTab> {
        self.active_tab_index.and_then(|i| self.tabs.get_mut(i))
    }

    pub fn total_resident_image_ram_bytes(&self) -> usize {
        self.tabs
            .iter()
            .map(ProjectTab::estimated_image_ram_bytes)
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_tabs_evicts_inactive_full_res_buffers() {
        let mut ws = WorkspaceState::default();
        ws.open_tab("t1", Project::new("p1", "Shirt"));
        ws.active_tab_mut().expect("t1").active_full_res_bytes = Some(vec![1u8; 4096]);
        assert_eq!(ws.total_resident_image_ram_bytes(), 4096);

        ws.open_tab("t2", Project::new("p2", "Trouser"));
        assert!(ws.tabs[0].active_full_res_bytes.is_none());
        assert_eq!(ws.total_resident_image_ram_bytes(), 0);
        assert_eq!(ws.active_tab_index, Some(1));
    }
}
