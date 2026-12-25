use super::*;

const MAX_DIFFICULTIES: usize = 4;

/// Permanent-Temporary value.
/// A way of storing a configurable value that also allows temporary changes.
pub struct PTValue<T> {
    pub permanent: T,
    pub temporary: T,
}

impl<T: Copy> PTValue<T> {
    pub fn new(value: T) -> Self {
        Self {
            permanent: value,
            temporary: value,
        }
    }
}

pub struct Editor {
    pub context: Context,
    /// Real time (in seconds) passed since starting the editor.
    pub real_time: FloatTime,
    pub config: EditorConfig,
    pub render_options: RenderOptions,
    pub cursor_world_pos: vec2<Coord>,
    pub cursor_world_pos_snapped: vec2<Coord>,
    pub drag: Option<Drag>,

    pub confirm_popup: Option<ConfirmPopup<ConfirmAction>>,

    pub tab: EditorTab,
    /// Whether to exit the editor on the next frame.
    pub exit: bool,

    pub grid: Grid,
    pub view_zoom: SecondOrderState<f32>,
    pub music_timer: FloatTime,
    pub snap_to_grid: PTValue<bool>,
    /// Whether to visualize the lights' movement for the current beat.
    pub visualize_beat: bool,
    /// Whether to only render the selected light.
    pub show_only_selected: bool,
    /// Whether to apply camera vfx transformation in editor view.
    pub camera_freeze: bool,
    /// Whether to preview vfx in the editor game view.
    pub preview_vfx: bool,

    pub group: PlayGroup,
    pub level_edit: Option<LevelEditor>,
}

#[derive(Debug)]
pub struct Drag {
    /// Whether we just clicked or actually starting moving.
    pub moved: bool,
    pub from_screen: vec2<f32>,
    /// Unsnapped cursor position.
    pub from_world_raw: vec2<Coord>,
    pub from_world: vec2<Coord>,
    pub from_real_time: FloatTime,
    pub from_beat: Time,
    pub target: DragTarget,
}

#[derive(Debug, Clone)]
pub enum DragTarget {
    SelectionArea {
        original: Selection,
        extra: Selection,
    },
    Camera {
        initial_center: vec2<Coord>,
    },
    SelectionAreaTimeline {
        original: Selection,
    },
    TimelineEvent {
        initial_time: Time,
        /// (index, initial time of the target)
        targets: Vec<(EditorEventIdx, Time)>,
    },
    /// Move the whole light event through time and space.
    Light {
        /// Whether it was the second click on the light.
        /// If the drag is short, waypoints will be toggled.
        double: bool,
        lights: Vec<DragLight>,
        light_anchor: LightId,
        anchor_offset: vec2<Coord>,
        anchor_offset_time: Time,
    },
    WaypointMove {
        light: LightId,
        waypoints: Vec<DragWaypoint>,
        anchor: WaypointId,
        anchor_offset: vec2<Coord>,
        anchor_offset_time: Time,
    },
    WaypointScale {
        light: LightId,
        waypoint: WaypointId,
        initial_scale: Coord,
        scale_direction: vec2<Coord>,
    },
}

#[derive(Debug, Clone)]
pub struct DragLight {
    pub id: LightId,
}

#[derive(Debug, Clone)]
pub struct DragWaypoint {
    pub id: WaypointId,
}

impl Editor {
    pub fn new(context: Context, config: EditorConfig, group: PlayGroup) -> Self {
        Self {
            context: context.clone(),
            real_time: FloatTime::ZERO,
            render_options: RenderOptions {
                show_grid: true,
                hide_ui: false,
            },
            cursor_world_pos: vec2::ZERO,
            cursor_world_pos_snapped: vec2::ZERO,
            drag: None,

            confirm_popup: None,

            tab: EditorTab::Config,
            exit: false,

            grid: Grid::new_with(config.grid.clone()),
            view_zoom: SecondOrderState::new(3.0, 1.0, 1.0, 1.0),
            visualize_beat: true,
            show_only_selected: false,
            camera_freeze: false,
            preview_vfx: true,
            snap_to_grid: PTValue::new(true),
            music_timer: FloatTime::ZERO,

            group,
            level_edit: None,
            config,
        }
    }

    pub fn set_music_offset(&mut self, offset: Time) {
        // TODO: have a modified version of full level and meta so we dont have to save every frame
        if self.cannot_edit_assets() {
            return;
        }

        let mut new_group = self.group.cached.local.data.clone();
        new_group.music_offset = offset;

        if let Some(group) =
            self.context
                .local
                .update_group(self.group.group_index, new_group, None)
        {
            self.group.cached = group;
        } else {
            log::error!("Failed to update the level cache");
        }
    }

    pub fn delete_level(&mut self, level_index: usize) {
        if self.cannot_edit_assets() {
            return;
        }

        if let Some(level_editor) = &self.level_edit
            && level_index == level_editor.static_level.level_index
        {
            self.level_edit = None;
        }

        if !(0..self.group.cached.local.data.levels.len()).contains(&level_index) {
            log::error!("Tried to remove a level by an invalid index {level_index}");
            return;
        }

        let mut new_group = self.group.cached.local.data.clone();
        new_group.levels.remove(level_index);

        let mut new_meta = self.group.cached.local.meta.clone();
        new_meta.levels.remove(level_index);

        if let Some(group) =
            self.context
                .local
                .update_group_and_meta(self.group.group_index, new_group, new_meta)
        {
            self.group.cached = group;
        } else {
            log::error!("Failed to update the level cache");
        }
    }

    pub fn create_new_level(&mut self) {
        if self.cannot_edit_assets() {
            return;
        }

        if self.group.cached.local.data.levels.len() >= MAX_DIFFICULTIES {
            log::warn!("Reached max number of difficulties");
            return;
        }

        let mut new_group = self.group.cached.local.data.clone();
        let mut new_meta = self.group.cached.local.meta.clone();
        let bpm = r32(120.0);
        new_group.levels.push(Rc::new(Level::new(bpm)));
        new_meta.levels.push(LevelInfo {
            id: 0,
            name: "New Diff".into(),
            authors: Vec::new(),
            hash: String::new(),
        });

        if let Some(group) =
            self.context
                .local
                .update_group_and_meta(self.group.group_index, new_group, new_meta)
        {
            self.group.cached = group;
        } else {
            log::error!("Failed to update the level cache");
        }
    }

    pub fn move_level_low(&mut self, level_index: usize) {
        let Some(swap_with) = level_index.checked_sub(1) else {
            return;
        };
        self.swap_levels(level_index, swap_with);
    }

    pub fn move_level_high(&mut self, level_index: usize) {
        self.swap_levels(level_index, level_index + 1);
    }

    pub fn swap_levels(&mut self, i: usize, j: usize) {
        if self.cannot_edit_assets() {
            return;
        }

        let levels = &self.group.cached.local.data.levels;
        if !(0..levels.len()).contains(&i) || !(0..levels.len()).contains(&j) {
            log::error!("Invalid indices to swap levels");
            return;
        }

        let mut new_group = self.group.cached.local.data.clone();
        let mut new_meta = self.group.cached.local.meta.clone();
        new_group.levels.swap(i, j);
        new_meta.levels.swap(i, j);

        if let Some(group) =
            self.context
                .local
                .update_group_and_meta(self.group.group_index, new_group, new_meta)
        {
            if let Some(level_editor) = &mut self.level_edit {
                let active = &mut level_editor.static_level.level_index;
                if i == *active {
                    *active = j;
                } else if j == *active {
                    *active = i;
                }
            }
            self.group.cached = group;
        } else {
            log::error!("Failed to update the level cache");
        }
    }

    pub fn change_level(&mut self, level_index: usize) {
        if let (Some(level), Some(meta)) = (
            self.group.cached.local.data.levels.get(level_index),
            self.group.cached.local.meta.levels.get(level_index),
        ) {
            log::debug!("Changing to level {}", meta.name);

            let level = PlayLevel {
                group: self.group.clone(),
                level_index,
                music_offset: self.group.cached.local.data.music_offset,
                level: LevelFull {
                    meta: meta.clone(),
                    data: level.clone(),
                },
                config: LevelConfig::default(),
                editor: true,
                start_time: Time::ZERO,
                end_time: None,
                transition_button: None,
                showcase: false,
            };

            let editor = self.level_edit.take().map_or_else(
                || {
                    LevelEditor::new(
                        self.context.clone(),
                        level.clone(),
                        self.visualize_beat,
                        self.show_only_selected,
                    )
                },
                |editor| {
                    editor.change_level(level.clone(), self.visualize_beat, self.show_only_selected)
                },
            );
            self.level_edit = Some(editor);
        }
    }

    /// Exit the editor.
    fn exit(&mut self) {
        // TODO: check unsaved changes
        self.exit = true;
    }

    fn cannot_edit_assets(&mut self) -> bool {
        if self.group.cached.local.loaded_from_assets {
            self.popup_confirm(
                ConfirmAction::Noop,
                "You cannot edit official levels",
                "Ok",
                "Fine",
            );
            true
        } else {
            false
        }
    }

    pub fn save(&mut self) {
        if self.cannot_edit_assets() {
            return;
        }

        let Some(level_editor) = &mut self.level_edit else {
            // Save whole group
            // NOTE: null action, but it might update the saved format/version
            if let Some(group) = self.context.local.update_group(
                self.group.group_index,
                self.group.cached.local.data.clone(),
                None,
            ) {
                self.group.cached = group;
            } else {
                log::error!("Failed to write levelset data");
            }
            return;
        };

        // Save level
        if let Some((group, level)) = self.context.local.update_level(
            level_editor.static_level.group.group_index,
            level_editor.static_level.level_index,
            level_editor.level.clone(),
        ) {
            level_editor.model.level.level = level;
            level_editor.changed_cache = Some(false);
            self.group.cached = group;
        } else {
            log::error!("Failed to update the level cache");
        }
    }

    /// Check whether the level has been changed.
    pub fn is_changed(&self) -> bool {
        if let Some(level_editor) = &self.level_edit {
            let Some(cached) = self
                .group
                .cached
                .local
                .data
                .levels
                .get(level_editor.static_level.level_index)
            else {
                return true;
            };
            let level_changed = level_editor.level != **cached;
            if level_changed {
                return true;
            }
        }
        false
    }

    /// Checks whether the level might have been changed (possible false negative) using a cache.
    /// More efficient than [`Self::is_changed`] but might not react to changes immediately.
    pub fn is_changed_cached(&mut self) -> bool {
        let Some(level_editor) = &mut self.level_edit else {
            return false;
        };
        match level_editor.changed_cache {
            Some(c) => c,
            None => {
                let changed = self.is_changed();
                if let Some(level_editor) = &mut self.level_edit {
                    level_editor.changed_cache = Some(changed);
                }
                changed
            }
        }
    }

    /// Create a popup window with a message for the given action.
    pub fn popup_confirm(
        &mut self,
        action: ConfirmAction,
        message: impl Into<Name>,
        confirm_text: impl Into<Name>,
        discard_text: impl Into<Name>,
    ) {
        let (confirm_color, title) = match action {
            ConfirmAction::Noop => (ThemeColor::Light, ""),
            ConfirmAction::ExitUnsaved => (ThemeColor::Danger, "Exit the editor?"),
            ConfirmAction::ChangeLevelUnsaved(_) => {
                (ThemeColor::Danger, "Switch to another difficulty?")
            }
            ConfirmAction::DeleteDiff(_) => (ThemeColor::Danger, "Delete this difficulty?"),
        };
        self.confirm_popup = Some(ConfirmPopup {
            action,
            title: title.into(),
            message: message.into(),
            confirm_text: confirm_text.into(),
            confirm_color,
            discard_text: discard_text.into(),
        });
    }

    /// Confirm the popup action and execute it.
    pub fn confirm_action(&mut self) {
        let Some(popup) = self.confirm_popup.take() else {
            return;
        };
        match popup.action {
            ConfirmAction::Noop => {}
            ConfirmAction::ExitUnsaved => self.exit(),
            ConfirmAction::ChangeLevelUnsaved(index) => self.change_level(index),
            ConfirmAction::DeleteDiff(index) => self.delete_level(index),
        }
    }

    pub fn scroll_time_by(&mut self, scroll_speed: ScrollSpeed, scroll: i64) {
        let Some(level_editor) = &mut self.level_edit else {
            return;
        };

        let scroll_speed = match scroll_speed {
            ScrollSpeed::Slow => level_editor.beat_snap,
            ScrollSpeed::Normal => BeatTime::WHOLE,
            ScrollSpeed::Fast => self.config.timeline.fast_speed,
        };
        let mut scroll = scroll_speed * scroll;

        // Scroll a fixed beat time while respecting timing points
        let mut target = level_editor.current_time.target;
        while scroll.units() != 0 {
            let timing_index = level_editor.level.timing.get_timing_index(target);
            match level_editor.level.timing.points.get(timing_index) {
                Some(mut point) => {
                    // When on top of the timing point and scrolling backwards
                    // consider the beat time of the previous timing point
                    if target == point.time
                        && scroll.units() < 0
                        && let Some(p) = level_editor
                            .level
                            .timing
                            .points
                            .get(timing_index.saturating_sub(1))
                    {
                        point = p;
                    }

                    let mut delta = scroll.as_time(point.beat_time);
                    let t = target + delta;
                    if target > point.time && t < point.time {
                        // Scrolling to time before this timing point
                        delta = point.time - target;
                    } else if let Some(next) =
                        level_editor.level.timing.points.get(timing_index + 1)
                        && t > next.time
                    {
                        // Scrolling to the next timing point
                        delta = next.time - target;
                    }
                    target += delta;
                    scroll -= BeatTime::from_beats_float(time_to_seconds(delta) / point.beat_time)
                }
                None => {
                    target += scroll.as_time(r32(60.0 / 150.0));
                    scroll -= scroll;
                }
            }
        }

        level_editor.scroll_time(Change::Set(target));
        if let Some(music) = &level_editor.static_level.group.music
            && self.config.playback_duration > FloatTime::ZERO
        {
            self.context
                .music
                .play_from_time(music, level_editor.current_time.target, false);
            self.music_timer = self.config.playback_duration;
        }
    }
}
