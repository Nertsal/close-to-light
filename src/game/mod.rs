mod ui;

pub use self::ui::GameUI;
use self::ui::UiContext;

use crate::{
    menu::GameOptions,
    prelude::*,
    render::{game::GameRender, post::PostRender},
};

use ctl_local::Leaderboard;
use geng_utils::key::EventKey;

/// Max world distance within which the cursor is considered aligned with the paused state.
const CURSOR_ALIGNMENT_RANGE: f32 = 0.1;

/// How long (in seconds) you have to hold the restart key to restart the level.
const HOLD_RESTART_DURATION: f32 = 0.7;

enum PauseState {
    Normal {
        /// Set to `true` when the cursor is aligned with the paused state.
        cursor_aligned: bool,
    },
}

pub struct Game {
    context: Context,
    transition: Option<geng::state::Transition>,
    render: GameRender,
    post: PostRender,
    options: GameOptions,

    model: Model,
    debug_mode: bool,

    pause_player: Player,
    pause_state: Option<PauseState>,
    was_paused: bool,

    framebuffer_size: vec2<usize>,
    delta_time: FloatTime,

    active_touch: Option<u64>,
    hide_ui: bool,
    ui: GameUI,
    ui_focused: bool,
    ui_context: UiContext,
}

impl Game {
    pub fn new(context: Context, level: PlayLevel, mut leaderboard: Leaderboard) -> Self {
        if let Some(music) = &level.group.music {
            context.set_status(format!(
                "Playing {} - {}",
                music.meta.name, level.level.meta.name
            ));
        }

        if level.group.music.is_none() {
            log::warn!(
                "Starting level {:?} but no music got loaded.",
                level.level.meta.name
            );
        }

        // Refresh leaderboard
        let category = ctl_core::score::ScoreCategory::new(
            level.config.modifiers.clone(),
            level.config.health.clone(),
        );
        let score = Score::new(category.mods.multiplier());
        let meta = ctl_core::score::ScoreMeta::new_category(category, score, R32::ZERO);
        leaderboard.get_mut().reload_submit(
            None,
            false,
            level
                .group
                .music
                .as_ref()
                .map(|music| music.meta.clone())
                .unwrap_or_default(),
            level.level.meta.clone(),
            meta,
        );

        Self::preloaded(
            context.clone(),
            Model::new(context, level.clone(), leaderboard),
        )
    }

    fn preloaded(context: Context, model: Model) -> Self {
        Self {
            framebuffer_size: vec2(1, 1),
            delta_time: r32(0.1),

            active_touch: None,
            hide_ui: false,
            ui: GameUI::new(&context),
            ui_focused: false,
            ui_context: UiContext::new(context.clone()),

            pause_player: {
                let mut player = model.player.clone();
                player.collider = Collider::new(player.collider.position, Shape::circle(r32(0.1)));
                player
            },
            pause_state: None,
            was_paused: false,

            options: GameOptions::new(context.clone(), model.leaderboard.clone()),
            model,
            debug_mode: false,

            transition: None,
            render: GameRender::new(context.clone()),
            post: PostRender::new(&context),
            context,
        }
    }

    fn enable_touch_mod(&mut self) {
        self.model.level.config.modifiers.touch = true;
    }

    fn is_paused(&self) -> bool {
        self.ui.pause.window.show.time.is_above_min()
            || match self.pause_state {
                None => false,
                Some(PauseState::Normal { cursor_aligned }) => !cursor_aligned,
            }
    }

    fn toggle_pause(&mut self) {
        if self.is_paused() {
            self.unpause();
        } else if !self.model.state.ended() {
            self.pause();
        }
    }

    fn pause(&mut self) {
        self.ui.pause.window.request = Some(ctl_ui::WidgetRequest::Open);
        self.pause_state = Some(PauseState::Normal {
            cursor_aligned: false,
        });
        self.context.music.stop();
    }

    fn unpause(&mut self) {
        self.ui.pause.window.request = Some(ctl_ui::WidgetRequest::Close);
    }

    fn retry(&mut self) {
        self.unpause();
        self.pause_state = None;
        self.model.restart(false);
    }
}

impl geng::State for Game {
    fn transition(&mut self) -> Option<geng::state::Transition> {
        let trans = self.transition.take();

        if trans.is_some() {
            self.context.pop_status();
        }

        trans
    }

    fn draw(&mut self, framebuffer: &mut ugli::Framebuffer) {
        self.framebuffer_size = framebuffer.size();
        let options = self.context.get_options();
        let theme = options
            .theme
            .swap(self.model.vfx.palette_swap.current.as_f32());
        ugli::clear(framebuffer, Some(theme.dark), None, None);
        let is_paused = self.is_paused();

        let buffer = &mut self.post.begin(framebuffer.size(), theme.dark);

        let fading = self.model.restart_button.is_fading() || self.model.exit_button.is_fading();
        let flashlight_mode = !self.model.state.ended();

        if self.model.level.showcase {
            let t = if self.model.state.ended() {
                crate::util::smoothstep(
                    1.0 - (self.model.switch_time.as_f32() / 0.5).clamp(0.0, 1.0),
                )
            } else {
                1.0
            };
            let mut options = self.context.get_options();
            options.cursor.inner_radius = 0.15 * t;
            self.context.set_options(options.clone());
            self.model.player.collider.shape = Shape::circle(r32(0.5 * t));
        }

        self.render
            .draw_world(&self.model, self.debug_mode, self.hide_ui, buffer);

        // Loss transition
        let loss_t = match self.model.state {
            State::Lost { .. } => {
                let duration = 1.0;
                Some(
                    (1.0 - (self.model.switch_time.as_f32() / duration - 1.0).abs())
                        .clamp(0.0, 1.0),
                )
            }
            _ => None,
        };

        // Render just the scanlines effect on the world
        // and apply the flashlight effect before the UI and full postprocessing
        self.post.self_process(
            &Options {
                graphics: ctl_assets::GraphicsOptions {
                    crt: ctl_assets::GraphicsCrtOptions {
                        enabled: options.graphics.crt.enabled,
                        curvature: 0.0,
                        vignette: 0.0,
                        scanlines: if flashlight_mode {
                            options.graphics.crt.scanlines
                        } else {
                            0.0
                        },
                    },
                    ..options.graphics.clone()
                },
                ..options.clone()
            },
            crate::render::post::PostVfx::new(
                &Vfx::new(), // Real vfx are rendered later
                self.model.real_time,
                options.graphics.crt.enabled,
                options.graphics.colors,
            ),
        );
        {
            let mut spotlight = if self.model.level.config.modifiers.light.is_some() {
                1.0
            } else {
                self.model.vfx.spotlight.value.current.as_f32()
            };
            // Transition at start/end of level
            let transition = match self.model.state {
                State::Starting { .. } => (self.model.switch_time.as_f32() / 1.5).clamp(0.0, 1.0),
                State::Lost { .. } | State::Finished => {
                    (1.0 - self.model.switch_time.as_f32() / 1.5).clamp(0.0, 1.0)
                }
                _ => 1.0,
            };
            spotlight *= transition;
            spotlight = spotlight.max(loss_t.map_or(0.0, |t| t * 0.9 + 0.1) * 0.8);
            let mask = match self.model.level.config.modifiers.light {
                Some(LightMode::Flashlight) => &self.render.cursor_sdf,
                Some(LightMode::Spotlight) => &self.render.lights_sdf,
                None => &self.render.lights_sdf,
            };
            self.post.apply_sdf_mask(mask, spotlight);
        }
        let buffer = &mut self.post.continu();

        if !fading {
            self.ui_focused = self.ui.layout(
                &mut self.model,
                Aabb2::ZERO.extend_positive(buffer.size().as_f32()),
                &mut self.ui_context,
                &mut self.options,
            );
            self.render.draw_ui(
                &self.ui,
                &self.model,
                &self.options,
                self.debug_mode,
                self.hide_ui,
                buffer,
            );
        }
        self.ui_context.frame_end();

        // Render player on top of UI when gameplay is done
        // to be compatible with flashlight mod
        if !self.model.level.config.modifiers.clean_auto && !flashlight_mode {
            let mut dither_buffer = self.render.dither.start();
            self.render.util.draw_player(
                &self.model.player,
                &self.model.camera,
                &mut dither_buffer,
            );

            if self.model.level.showcase
                && self.model.state.ended()
                && let Some(music) = &self.model.level.group.music
            {
                let level_info = &self.model.level.level.meta;
                let music_info = &music.meta;

                // Outro screen
                let t = ((self.model.switch_time).as_f32() / 2.5).clamp(0.0, 1.0);
                let light = crate::util::with_alpha(crate::render::THEME.light, t);
                let buffer = &mut dither_buffer;

                if let Ok(pos) = self
                    .model
                    .camera
                    .world_to_screen(buffer.size().as_f32(), vec2(0.0, 3.0))
                {
                    self.render.ui.draw_texture(
                        Aabb2::point(pos),
                        &self.context.assets.sprites.title,
                        light,
                        2.0,
                        buffer,
                    );
                }
                self.render.util.draw_text(
                    &music_info.name,
                    vec2(0.0, -0.0),
                    ctl_render_core::TextRenderOptions::new(1.2).color(light),
                    &self.model.camera,
                    buffer,
                );
                self.render.util.draw_text(
                    format!("music by {}", music_info.authors()),
                    vec2(0.0, -1.2),
                    ctl_render_core::TextRenderOptions::new(0.7).color(light),
                    &self.model.camera,
                    buffer,
                );
                self.render.util.draw_text(
                    format!("level by {}", level_info.authors()),
                    vec2(0.0, -1.9),
                    ctl_render_core::TextRenderOptions::new(0.7).color(light),
                    &self.model.camera,
                    buffer,
                );
            }

            self.render
                .dither
                .finish(self.model.real_time, &theme.transparent());
            geng_utils::texture::DrawTexture::new(self.render.dither.get_buffer())
                .fit_screen(vec2(0.5, 0.5), buffer)
                .draw(&geng::PixelPerfectCamera, &self.context.geng, buffer);
        }

        if is_paused {
            let ui = &self.ui.pause;

            self.render.ui.draw_quad(
                Aabb2::ZERO.extend_positive(framebuffer.size().as_f32()),
                crate::util::with_alpha(Rgba::BLACK, 0.25),
                buffer,
            );

            // Pause menu
            let width = self.ui_context.font_size * 0.2;
            self.render.ui.fill_quad_width(
                ui.state.position,
                width,
                crate::util::with_alpha(theme.dark, 0.9),
                buffer,
            );
            self.render
                .ui
                .draw_text_colored(&ui.title, theme.light, buffer);
            self.render.ui.draw_button(&ui.resume, theme, buffer);
            self.render.ui.draw_button(&ui.retry, theme, buffer);
            self.render.ui.draw_button(&ui.quit, theme, buffer);
            self.render
                .ui
                .draw_outline(ui.state.position, width, theme.light, buffer);

            // Pause cursor
            let mut dither_buffer = self.render.dither.start();
            self.render.util.draw_player(
                &self.pause_player,
                &self.model.camera,
                &mut dither_buffer,
            );
            self.render
                .dither
                .finish(self.model.real_time, &theme.transparent());
            geng_utils::texture::DrawTexture::new(self.render.dither.get_buffer())
                .fit_screen(vec2(0.5, 0.5), buffer)
                .draw(&geng::PixelPerfectCamera, &self.context.geng, buffer);

            if let Some(PauseState::Normal {
                cursor_aligned: false,
            }) = self.pause_state
                && ui.window.show.time.is_min()
            {
                self.render.util.draw_text(
                    "Align cursors to resume",
                    vec2(0.0, -3.0).as_r32(),
                    ctl_render_core::TextRenderOptions::new(0.9).color(theme.light),
                    &ctl_logic::default_camera(),
                    buffer,
                );
            }
        }

        // Restart and quit icon
        for (icon, timer) in [
            (&self.ui.restart, &self.ui.restart_timer),
            (&self.ui.quit, &self.ui.quit_timer),
        ] {
            let t = timer.get_ratio().as_f32();
            let pos = geng_utils::pixel::pixel_perfect_aabb(
                icon.state.position.center(),
                vec2(0.5, 0.5),
                (icon.texture.size().as_f32() * icon.pixel_scale).map(|x| x.round() as usize),
                &geng::PixelPerfectCamera,
                buffer.size().as_f32(),
            );
            let transform = mat3::translate(pos.center()) * mat3::scale(pos.size());
            let color = theme.get_color(icon.color);
            ugli::draw(
                buffer,
                &self.context.assets.shaders.radial_texture,
                ugli::DrawMode::TriangleFan,
                &ugli::VertexBuffer::new_dynamic(
                    self.context.geng.ugli(),
                    geng_utils::geometry::unit_quad()
                        .map(|mut pos| {
                            pos.a_vt =
                                (pos.a_vt * icon.texture.uv.size()) + icon.texture.uv.bottom_left();
                            pos
                        })
                        .to_vec(),
                ),
                (
                    ugli::uniforms! {
                        u_model_matrix: transform,
                        u_color: color,
                        u_texture: &*icon.texture.texture,
                        u_angle: Angle::from_degrees(90.0).as_radians(),
                        u_angle_range: Angle::from_degrees(-360.0).as_radians() * t,
                    },
                    &geng::PixelPerfectCamera.uniforms(buffer.size().as_f32()),
                ),
                ugli::DrawParameters::default(),
            );
        }

        let mut options = options.clone();
        if flashlight_mode {
            // in flashlight mode scanlines are rendered before masking
            options.graphics.crt.scanlines = 0.0;
        }

        let mut vfx = crate::render::post::PostVfx::new(
            &self.model.vfx,
            self.model.real_time,
            options.graphics.crt.enabled,
            options.graphics.colors,
        );

        // apply red light vignette feedback
        let danger_t = self.model.player.danger_cooldown.unwrap_or(FloatTime::ZERO);
        let loss_danger_t = loss_t.map_or(0.0, |t| t * 0.25 + 0.75);
        let danger_t = (danger_t.as_f32() / 0.25)
            .clamp(0.0, 1.0)
            .max(loss_danger_t);
        vfx.vignette_color = Color::lerp(Color::BLACK, theme.danger, danger_t); // red vignette
        vfx.vignette += 0.5 * danger_t;
        vfx.vignette_curve -= 2.0 * danger_t; // makes the vignette flatter so all screen is red

        self.post.post_process(&options, vfx, framebuffer);
    }

    fn handle_event(&mut self, event: geng::Event) {
        if self.ui_context.handle_event(&event) {
            return;
        }
        match event {
            geng::Event::KeyPress { key } => match key {
                geng::Key::Escape => {
                    self.toggle_pause();
                }
                geng::Key::F11 => self.context.geng.window().toggle_fullscreen(),
                geng::Key::F1 => self.hide_ui = !self.hide_ui,
                #[cfg(debug_assertions)]
                geng::Key::F2 => self.debug_mode = !self.debug_mode,
                _ => {}
            },
            geng::Event::MousePress {
                button: geng::MouseButton::Left,
            } => self.model.cursor_clicked = true,
            geng::Event::TouchStart(touch) if self.active_touch.is_none() => {
                self.enable_touch_mod();
                self.active_touch = Some(touch.id);
            }
            geng::Event::TouchMove(touch) if Some(touch.id) == self.active_touch => {
                // TODO: extract into UiContext probably
                self.enable_touch_mod();
                self.ui_context.cursor.cursor_move(touch.position.as_f32());
            }
            geng::Event::TouchEnd(touch) if Some(touch.id) == self.active_touch => {
                self.active_touch = None;
            }
            _ => {}
        }
    }

    fn update(&mut self, delta_time: f64) {
        let delta_time = FloatTime::new(delta_time as _);
        self.context.update(delta_time);
        self.delta_time = delta_time;

        self.context
            .geng
            .window()
            .set_cursor_type(geng::CursorType::None);

        self.context.music.set_main_music_volume(0.0);

        self.model.leaderboard.get_mut().poll();
        if let Some(player) = self.model.leaderboard.get_loaded().player {
            self.model.player.info.id = player;
        }

        self.ui_context.update(delta_time.as_f32());

        let options = self.context.get_options();
        self.options.preview.update(
            delta_time,
            self.ui
                .options
                .options
                .gameplay
                .music_offset
                .state
                .hovered
                .then_some(options.gameplay.music_offset),
        );

        if self.is_paused() {
            if let Some(PauseState::Normal { cursor_aligned }) = &mut self.pause_state {
                *cursor_aligned = (self.model.player.collider.position
                    - self.pause_player.collider.position)
                    .len()
                    .as_f32()
                    <= CURSOR_ALIGNMENT_RANGE;
            }

            let ui = &self.ui.pause;
            if ui.resume.text.state.mouse_left.clicked {
                self.unpause();
            } else if ui.retry.text.state.mouse_left.clicked {
                self.retry();
            } else if ui.quit.text.state.mouse_left.clicked {
                self.transition = Some(geng::state::Transition::Pop);
            }
        }

        // Hold R to restart
        if self.model.state.started()
            && geng_utils::key::is_key_pressed(
                self.context.geng.window(),
                [EventKey::Key(geng::Key::R)],
            )
        {
            self.ui.restart_timer.change(delta_time);
            if self.ui.restart_timer.is_max() {
                self.model.restart(false);
                self.ui.restart_timer.set_ratio(R32::ZERO);
            }
        } else {
            self.ui.restart_timer.change(-delta_time * r32(2.0));
        }
        // Hold Escape to quit
        if geng_utils::key::is_key_pressed(
            self.context.geng.window(),
            [EventKey::Key(geng::Key::Escape)],
        ) {
            self.ui.quit_timer.change(delta_time);
            if self.ui.quit_timer.is_max() {
                self.model.transition = Some(Transition::Exit);
                self.ui.quit_timer.set_ratio(R32::ZERO);
            }
        } else {
            self.ui.quit_timer.change(-delta_time * r32(2.0));
        }

        if let Some(transition) = self.model.transition.take() {
            match transition {
                Transition::LoadLeaderboard { submit_score } => {
                    let score = &self.model.score;
                    let raw_score = score.calculated.combined;

                    let mut meta = ctl_core::score::ScoreMeta::new(
                        self.model.level.config.modifiers.clone(),
                        self.model.level.config.health.clone(),
                        score.clone(),
                        self.model.current_completion(),
                    );
                    meta.pauses = self.model.pauses.clone();

                    self.model.leaderboard.get_mut().reload_submit(
                        Some(raw_score),
                        submit_score,
                        self.model
                            .level
                            .group
                            .music
                            .as_ref()
                            .map(|music| music.meta.clone())
                            .unwrap_or_default(),
                        self.model.level.level.meta.clone(),
                        meta,
                    );
                }
                Transition::Exit => self.transition = Some(geng::state::Transition::Pop),
            }
        }
    }

    fn fixed_update(&mut self, delta_time: f64) {
        let delta_time = FloatTime::new(delta_time as _);
        let is_paused = self.is_paused();

        if self.was_paused && !is_paused {
            // Resume from pause
            self.model.resume_music();
        }

        let pos = self.ui_context.cursor.position;
        let game_pos = geng_utils::layout::fit_aabb(
            self.render.get_render_size().as_f32(),
            Aabb2::ZERO.extend_positive(self.framebuffer_size.as_f32()),
            vec2(0.5, 0.5),
        );
        let pos = pos - game_pos.bottom_left();
        let target_pos = self
            .model
            .camera
            .screen_to_world(game_pos.size(), pos)
            .as_r32();
        self.model.update(target_pos, delta_time, is_paused);
        self.model.cursor_clicked = false;

        self.pause_player.collider.position = target_pos;
        self.pause_player.update_tail(delta_time);

        self.was_paused = is_paused;
    }
}
