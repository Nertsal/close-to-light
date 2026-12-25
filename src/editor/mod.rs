mod action;
mod handle_event;

use crate::{
    prelude::*,
    render::{editor::EditorRender, post::PostRender},
};

pub use ctl_editor::{ui::*, *};
use ctl_local::Leaderboard;
use ctl_logic::{PlayGroup, PlayLevel};
use ctl_ui::{UiContext, layout::AreaOps};
use ctl_util::Change;

pub struct EditorState {
    context: Context,
    transition: Option<geng::state::Transition>,
    /// Stop music on the next `update` frame. Used when returning from F5 play to stop music.
    stop_music_next_frame: bool,
    render: EditorRender,
    post_render: PostRender,
    editor: Editor,
    framebuffer_size: vec2<usize>,
    delta_time: FloatTime,
    ui: EditorUi,
    ui_focused: bool,
    ui_context: UiContext,
    interpolation_cache: InterpolationCache,
    /// Used for touchpad input to better discretise scrolling.
    wheel_scroll: f32,
}

impl EditorState {
    pub fn new_group(context: Context, config: EditorConfig, group: PlayGroup) -> Self {
        let mut editor = Self {
            transition: None,
            stop_music_next_frame: true,
            render: EditorRender::new(context.clone()),
            post_render: PostRender::new(&context),
            framebuffer_size: vec2(1, 1),
            delta_time: r32(0.1),
            ui: EditorUi::new(context.clone()),
            ui_focused: false,
            ui_context: UiContext::new(context.clone()),
            editor: Editor::new(context.clone(), config, group),
            interpolation_cache: InterpolationCache::new(),
            wheel_scroll: 0.0,
            context,
        };
        editor.context.set_status("In Editor");
        editor.editor.popup_confirm(
            ConfirmAction::Noop,
            "Editor is in beta, bugs might happen >_<",
            "Ok",
            "I know",
        );
        editor
    }

    pub fn new_level(context: Context, config: EditorConfig, level: PlayLevel) -> Self {
        let mut editor = Self::new_group(context.clone(), config, level.group.clone());
        editor.editor.tab = EditorTab::Edit;
        editor.editor.level_edit = Some(LevelEditor::new(context, level, true, false));
        editor
    }

    fn snap_pos_grid(&self, pos: vec2<Coord>) -> vec2<Coord> {
        self.editor.grid.snap_pos(pos)
    }

    // TODO: scale snap
    // fn snap_distance_grid(&self, distance: Coord) -> Coord {
    //     self.snap_pos_grid(vec2(distance, Coord::ZERO)).x
    // }

    fn update_level_editor(&mut self, delta_time: FloatTime) {
        let Some(level_editor) = &mut self.editor.level_edit else {
            return;
        };

        let last_time = level_editor.current_time.value;
        level_editor.real_time += delta_time;
        level_editor.current_time.update(delta_time);
        level_editor.timeline_zoom.update(delta_time.as_f32());
        let time_scroll = time_to_seconds(level_editor.current_time.value - last_time);

        if self.editor.music_timer > FloatTime::ZERO {
            self.editor.music_timer -= delta_time;
            if self.editor.music_timer <= FloatTime::ZERO {
                self.context.music.stop();
            }
        }

        level_editor.model.vfx.update(delta_time);

        level_editor.selection.update(&level_editor.level);

        // TODO: maybe config option?
        // if let Some(waypoints) = &level_editor.level_state.waypoints {
        //     if let Some(waypoint) = waypoints.selected {
        //         if let Some(event) = level_editor.level.events.get(waypoints.light.event) {
        //             if let Event::Light(light) = &event.event {
        //                 // Set current time to align with the selected waypoint
        //                 if let Some(time) = light.movement.get_time(waypoint) {
        //                     level_editor.current_time = event.time + time;
        //                 }
        //             }
        //         }
        //     }
        // }

        if level_editor.scrolling_time {
            level_editor.was_scrolling_time = true;
        } else {
            // TODO: potentially config option?
            // if level_editor.was_scrolling_time {
            //     // Stopped scrolling
            //     if let Some(music) = &level_editor.static_level.group.music {
            //         // Play some music
            //         self.context
            //             .music
            //             .play_from_time(music, level_editor.current_time.value);
            //         self.editor.music_timer = self.editor.config.playback_duration;
            //     }
            // }
            level_editor.was_scrolling_time = false;
        }

        level_editor.scrolling_time = false;

        if let EditingState::Playing {
            start_target_time,
            playing_time,
            ..
        } = &mut level_editor.state
        {
            // Scroll time forward
            *playing_time += delta_time;
            level_editor
                .current_time
                .snap_to(*start_target_time + seconds_to_time(*playing_time));

            // Camera shake
            level_editor
                .model
                .camera
                .shake(level_editor.model.vfx.camera_shake);
        } else {
            level_editor.model.camera.shake = vec2::ZERO;
        }
        // Camera interpolation
        let transform = if self.editor.camera_freeze {
            CameraTransform::default()
        } else {
            level_editor
                .model
                .vfx
                .get_camera_transform(level_editor.current_time.value)
        };
        level_editor
            .model
            .camera
            .center
            .snap_to(level_editor.camera_pan, delta_time.as_f32());
        level_editor.model.camera.rotation.target = transform.rotation;
        level_editor.model.camera.zoom.target = transform.zoom * r32(self.editor.view_zoom.current);
        level_editor.model.camera.update(delta_time);

        // Render
        let include_cursor = !self.ui_focused
            && (self.editor.render_options.hide_ui
                || self
                    .ui
                    .game
                    .position
                    .contains(self.ui_context.cursor.position));
        level_editor.render_lights(
            include_cursor.then_some(self.editor.cursor_world_pos),
            include_cursor.then_some(self.editor.cursor_world_pos_snapped),
            self.editor.visualize_beat,
            self.editor.show_only_selected,
            &mut self.interpolation_cache,
        );

        {
            let snap = self.editor.snap_to_grid.permanent;
            self.editor.snap_to_grid.temporary = if self
                .context
                .geng
                .window()
                .is_key_pressed(geng::Key::ControlLeft)
            {
                !snap
            } else {
                snap
            };
        }

        // Fire
        level_editor.model.level_state = level_editor.level_state.relevant().clone();
        let fire_delta_time = if let EditingState::Playing { .. } = level_editor.state {
            delta_time
        } else {
            delta_time + time_scroll.abs()
        };
        level_editor.model.update_fire(fire_delta_time);

        // Cursor
        let pos = self.ui_context.cursor.position;
        let pos = pos - self.ui_context.screen.bottom_left();
        let pos = level_editor
            .model
            .camera
            .screen_to_world(self.ui_context.screen.size(), pos)
            .as_r32();
        self.editor.cursor_world_pos = pos;
        self.editor.cursor_world_pos_snapped = if self.editor.snap_to_grid.temporary {
            self.snap_pos_grid(pos)
        } else {
            pos
        };
    }

    /// Start playing the game from the current time.
    fn play_game(&mut self) {
        let Some(level_editor) = &self.editor.level_edit else {
            return;
        };

        let level = ctl_logic::PlayLevel {
            editor: true,
            start_time: level_editor.current_time.target,
            music_offset: self.editor.group.cached.local.data.music_offset,
            level: LevelFull {
                meta: level_editor.static_level.level.meta.clone(),
                data: Rc::new(level_editor.level.clone()),
            },
            ..level_editor.static_level.clone()
        };

        self.transition = Some(geng::state::Transition::Push(Box::new(
            crate::game::Game::new(
                self.context.clone(),
                level,
                Leaderboard::empty(
                    &self.context.geng,
                    &self.context.local.fs,
                    &self.context.achievements,
                ),
            ),
        )));
        self.stop_music_next_frame = true;
    }
}

impl geng::State for EditorState {
    fn transition(&mut self) -> Option<geng::state::Transition> {
        let trans = self.transition.take();

        if let Some(geng::state::Transition::Pop) | Some(geng::state::Transition::Switch(_)) = trans
        {
            self.context.pop_status();
        }

        trans
    }

    fn update(&mut self, delta_time: f64) {
        let delta_time = FloatTime::new(delta_time as f32);
        self.context.update(delta_time);
        self.delta_time = delta_time;
        self.editor.real_time += delta_time;
        self.interpolation_cache.update();

        self.context.music.set_volume(1.0);
        self.context.music.set_main_music_volume(0.0);

        self.context.local.poll();
        self.context
            .geng
            .window()
            .set_cursor_type(geng::CursorType::Default);

        if self.transition.is_none() && std::mem::take(&mut self.stop_music_next_frame) {
            self.context.music.stop();
        }

        self.ui_context.update(delta_time.as_f32());
        self.editor.view_zoom.update(delta_time.as_f32());

        for action in self.update_drag() {
            self.execute(action);
        }

        self.update_level_editor(delta_time);

        if std::mem::take(&mut self.editor.exit) {
            self.execute(EditorStateAction::Exit);
        }

        self.interpolation_cache.clear_irrelevant();
    }

    fn handle_event(&mut self, event: geng::Event) {
        let actions = self.process_event(event);
        for action in actions {
            self.execute(action);
        }
    }

    fn draw(&mut self, framebuffer: &mut ugli::Framebuffer) {
        self.framebuffer_size = framebuffer.size();
        ugli::clear(framebuffer, Some(Color::BLACK), None, None);

        let options = self.context.get_options();
        let vfx = if self.editor.preview_vfx {
            self.editor
                .level_edit
                .as_ref()
                .map_or(Vfx::new(), |level| level.model.vfx.clone())
        } else {
            Vfx::new()
        };
        let game_post_vfx = crate::render::post::PostVfx::new(
            &vfx,
            self.editor.real_time,
            false,
            options.graphics.colors,
        );

        self.ui_context.state.frame_start();
        self.ui_context.geometry.update(framebuffer.size());
        self.ui_context.screen = Aabb2::ZERO
            .extend_positive(framebuffer.size().as_f32())
            .fit_aabb(vec2(16.0, 9.0), vec2::splat(0.5));
        let (can_focus, actions) = if !self.editor.render_options.hide_ui {
            let level_changed = self.editor.is_changed_cached();
            self.ui
                .layout(&self.editor, level_changed, &mut self.ui_context)
        } else {
            (true, vec![])
        };
        self.ui_focused = !can_focus;
        self.ui_context.frame_end();
        for action in actions {
            self.execute(action);
        }

        let buffer = &mut self
            .post_render
            .begin(framebuffer.size(), options.theme.dark);
        self.render.draw_editor(
            &self.editor,
            &mut self.interpolation_cache,
            &self.ui,
            &self.ui_context,
            game_post_vfx.clone(),
            buffer,
        );

        let editor_post_vfx = crate::render::post::PostVfx::minimal(
            game_post_vfx.time,
            options.graphics.crt.enabled,
            options.graphics.colors,
        );
        self.post_render
            .post_process(&options, editor_post_vfx, framebuffer);
    }
}
