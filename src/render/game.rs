use ctl_render_core::get_pixel_scale;

use super::{
    dither::DitherRender,
    mask::MaskedRender,
    ui::UiRender,
    util::{TextRenderOptions, UtilRender},
    *,
};

use crate::{game::GameUI, menu::GameOptions};

pub struct GameRender {
    context: Context,
    pub dither: DitherRender,
    masked: MaskedRender,
    masked2: MaskedRender,
    pub cursor_sdf: ugli::Texture,
    pub lights_sdf: ugli::Texture,
    pub util: UtilRender,
    pub ui: UiRender,

    font_size: f32,
    pixel_size: f32,
}

impl GameRender {
    pub fn new(context: Context) -> Self {
        Self {
            dither: DitherRender::new(&context.geng, &context.assets),
            masked: MaskedRender::new(&context.geng, &context.assets, vec2(1, 1)),
            masked2: MaskedRender::new(&context.geng, &context.assets, vec2(1, 1)),
            cursor_sdf: geng_utils::texture::new_texture(
                context.geng.ugli(),
                dither::DITHER_RESOLUTION,
            ),
            lights_sdf: geng_utils::texture::new_texture(
                context.geng.ugli(),
                dither::DITHER_RESOLUTION,
            ),
            util: UtilRender::new(context.clone()),
            ui: UiRender::new(context.clone()),
            context,

            font_size: 1.0,
            pixel_size: 1.0,
        }
    }

    pub fn get_render_size(&self) -> vec2<usize> {
        self.dither.get_render_size()
    }

    pub fn draw_world(
        &mut self,
        model: &Model,
        _debug_mode: bool,
        _hide_ui: bool,
        old_framebuffer: &mut ugli::Framebuffer,
    ) {
        self.dither.set_noise(1.0);
        let mut framebuffer = self.dither.start();
        let options = self.context.get_options();

        {
            // Light SDF
            let framebuffer = &mut geng_utils::texture::attach_texture(
                &mut self.lights_sdf,
                self.context.geng.ugli(),
            );
            ugli::clear(framebuffer, Some(Color::TRANSPARENT_BLACK), None, None);
            self.util
                .draw_level_sdf(&model.level_state, &model.camera, framebuffer);
        }
        {
            // Cursor SDF
            let framebuffer = &mut geng_utils::texture::attach_texture(
                &mut self.cursor_sdf,
                self.context.geng.ugli(),
            );
            ugli::clear(framebuffer, Some(Color::TRANSPARENT_BLACK), None, None);
            self.util.draw_light_sdf(
                &Collider::circle(model.player.collider.position, r32(1.0)),
                r32(-1.0),
                THEME.light,
                &model.camera,
                framebuffer,
            );
        }

        let camera = &model.camera;
        let locked_camera = &ctl_logic::default_camera();
        let theme = options.theme.swap(model.vfx.palette_swap.current.as_f32());
        let beat_time = model
            .level
            .level
            .data
            .timing
            .get_timing(model.play_time_ms)
            .beat_time;

        if !model.level.config.modifiers.hidden {
            // Lights
            for light in &model.level_state.lights {
                let color = if light.danger {
                    THEME.danger
                } else {
                    THEME.light
                };
                self.util.draw_light(
                    light,
                    color,
                    THEME.dark,
                    beat_time,
                    camera,
                    &mut framebuffer,
                );
            }

            self.util.draw_fire(
                model.real_time,
                &model.fire,
                &model.camera,
                &mut framebuffer,
            );
        }

        if let Some(button) = &model.transition_button {
            self.util
                .draw_button(button, "", &THEME, camera, &mut framebuffer);
        }

        let fading = model.restart_button.is_fading() || model.exit_button.is_fading();
        let end_screen = matches!(model.state, State::Lost { .. } | State::Finished);

        if !model.level.showcase {
            if end_screen {
                for (button, text) in [
                    (&model.restart_button, "RESTART"),
                    (&model.exit_button, "EXIT"),
                ] {
                    if fading && !button.is_fading() {
                        continue;
                    }
                    let button = smooth_button(button, model.button_time);
                    self.util
                        .draw_button(&button, text, &THEME, locked_camera, &mut framebuffer);
                }
            }

            if end_screen || model.transition_button.is_some() {
                self.util.draw_text(
                    "made in rust btw",
                    vec2(0.0, -3.0).as_r32(),
                    TextRenderOptions::new(0.5).color(THEME.dark),
                    locked_camera,
                    &mut framebuffer,
                );
            }
        }

        if options.cursor.show_rhythm_circles {
            // Rhythm feedback
            for rhythm in &model.rhythms {
                let color = if rhythm.perfect {
                    if options.cursor.show_rhythm_only_miss {
                        continue;
                    }
                    THEME.highlight
                } else {
                    THEME.danger
                };
                let t = rhythm.time.clone().map(|t| t as f32).get_ratio();

                let scale = r32(crate::util::smoothstep(1.0 - t));
                let mut visual = model
                    .player
                    .collider
                    .transformed(TransformLight { scale, ..default() });
                visual.position = rhythm.position;
                self.util
                    .draw_outline(&visual, 0.05, color, camera, &mut framebuffer);
            }
        }

        if !model.level.config.modifiers.clean_auto && !model.state.ended() {
            self.util
                .draw_player(&model.player, camera, &mut framebuffer);
        }

        if !model.level.showcase && !fading {
            let t = (model.switch_time.as_f32() / 3.0).min(1.0);
            // let t = crate::util::smoothstep(t);
            match model.state {
                State::Starting { .. } | State::Playing => {}
                State::Lost { .. } => {
                    let light = THEME.light.map_rgb(|x| x * t * 0.9);
                    let danger = THEME.danger.map_rgb(|x| x * 0.05);
                    self.util.draw_text(
                        "DARKNESS ABSORBS YOU",
                        vec2(0.0, 3.5).as_r32(),
                        TextRenderOptions::new(0.85).color(danger),
                        locked_camera,
                        &mut framebuffer,
                    );
                    self.util.draw_text(
                        "DARKNESS ABSORBS YOU",
                        vec2(0.0, 3.5).as_r32(),
                        TextRenderOptions::new(0.8).color(light),
                        locked_camera,
                        &mut framebuffer,
                    );
                }
                State::Finished => {
                    let color = THEME.light.map_rgb(|x| x * t);
                    self.util.draw_text(
                        "YOU CAUGHT THE LIGHT",
                        vec2(0.0, 3.5).as_r32(),
                        TextRenderOptions::new(1.0).color(color),
                        locked_camera,
                        &mut framebuffer,
                    );
                }
            }
        }

        // TODO: option
        // {
        //     // Rhythm
        //     let radius = 0.2;
        //     for rhythm in &model.rhythms {
        //         let t = rhythm.time.get_ratio().as_f32();

        //         let t = t * f32::PI;
        //         let (sin, cos) = t.sin_cos();
        //         let pos = vec2(0.0, 5.0 - radius) + vec2(cos, sin) * vec2(1.0, -0.2);

        //         let color = if rhythm.perfect {
        //             THEME.light
        //         } else {
        //             THEME.danger
        //         };

        //         self.geng.draw2d().draw2d(
        //             &mut framebuffer,
        //             camera,
        //             &draw2d::Ellipse::circle(pos, radius, color),
        //         );
        //     }
        // }

        let mut framebuffer = self.dither.finish(model.real_time, &theme);

        if !model.level.config.modifiers.sudden {
            // Telegraphs
            // NOTE: non-dithered to apply different coloring options
            for tele in &model.level_state.telegraphs {
                let mut color = if tele.light.danger {
                    theme.danger
                } else {
                    theme.get_color(options.graphics.lights.telegraph_color)
                };
                color = color.map_rgb(|x| x * options.graphics.lights.telegraph_brightness(0.0));
                self.util.draw_telegraph(
                    &tele.light.collider,
                    options.graphics.lights.telegraph_width,
                    color,
                    camera,
                    &mut framebuffer,
                );
            }
            // Waypoints
            // TODO: config
            // for waypoint in &model.level_state.waypoints {
            //     let color = if waypoint.light.danger {
            //         THEME.danger
            //     } else {
            //         THEME.light
            //     };
            //     self.util.draw_outline(
            //         &waypoint.light.collider,
            //         0.05,
            //         color,
            //         camera,
            //         &mut framebuffer,
            //     );
            // }
        }

        // Draw the dithered
        let aabb = Aabb2::ZERO.extend_positive(old_framebuffer.size().as_f32());
        geng_utils::texture::DrawTexture::new(self.dither.get_buffer())
            .fit(aabb, vec2(0.5, 0.5))
            .draw(
                &geng::PixelPerfectCamera,
                &self.context.geng,
                old_framebuffer,
            );
    }

    pub fn draw_ui(
        &mut self,
        ui: &GameUI,
        model: &Model,
        game_options: &GameOptions,
        debug_mode: bool,
        hide_ui: bool,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        self.font_size = framebuffer.size().y as f32 * 0.04;
        self.pixel_size = get_pixel_scale(framebuffer.size());
        self.masked.update_size(framebuffer.size());
        self.masked2.update_size(framebuffer.size());

        let options = self.context.get_options();
        let theme = options.theme.swap(model.vfx.palette_swap.current.as_f32());

        // Draw player health bar
        if let State::Playing = model.state
            && !hide_ui
            && !model.level.config.modifiers.clean_auto
        {
            self.util.draw_health(&model.player, theme, framebuffer);
        }

        let accuracy = model.score.calculated.accuracy.as_f32() * 100.0;
        // let precision = model.score.calculated.precision.as_f32() * 100.0;

        let locked_camera = &ctl_logic::default_camera();

        if let State::Lost { .. } | State::Finished = model.state {
        } else if !hide_ui && !model.level.config.modifiers.clean_auto {
            // Score
            self.util.draw_text(
                "SCORE",
                vec2(-8.5, 4.85).as_r32(),
                TextRenderOptions::new(0.85)
                    .color(theme.light)
                    .align(vec2(0.0, 1.0)),
                locked_camera,
                framebuffer,
            );
            self.util.draw_text(
                format!("{}", model.score.calculated.combined),
                vec2(-8.5, 4.3).as_r32(),
                TextRenderOptions::new(0.8)
                    .color(theme.light)
                    .align(vec2(0.0, 1.0)),
                locked_camera,
                framebuffer,
            );

            // Accuracy
            self.util.draw_text(
                format!("{:3.2}%", accuracy),
                vec2(-8.5, 3.7).as_r32(),
                TextRenderOptions::new(0.4)
                    .color(theme.light)
                    .align(vec2(0.0, 1.0)),
                locked_camera,
                framebuffer,
            );

            // self.util.draw_text(
            //     format!("{:3.2}%", precision),
            //     vec2(-8.0, 3.5).as_r32(),
            //     TextRenderOptions::new(0.7)
            //         .color(theme.light)
            //         .align(vec2(0.0, 0.5)),
            //     locked_camera,
            //     framebuffer,
            // );

            // {
            // // Rank letter
            //     let completion = model.current_completion();
            //     let grade = model.score.calculate_grade(completion);
            //     let grade_texture = self.context.assets.get_grade(grade);

            //     let rank_world_pos = vec2(-6.0, 4.0);
            //     let rank_screen_pos = crate::util::world_to_screen(
            //         locked_camera,
            //         framebuffer.size().as_f32(),
            //         rank_world_pos,
            //     );
            //     let rank_quad = Aabb2::point(rank_screen_pos);
            //     let grade_color = match grade {
            //         ScoreGrade::F => theme.danger,
            //         _ => theme.highlight,
            //     };

            //     self.ui
            //         .draw_subtexture(rank_quad, &grade_texture, grade_color, 3.5, framebuffer);
            // }

            // Modifiers
            let position = Aabb2::point(vec2(8.0, 4.0)).extend_uniform(0.3);
            for (i, modifier) in model.level.config.modifiers.iter().enumerate() {
                let position = position.translate(vec2(-(i as f32), 0.0) * position.size());
                if let Ok(position) =
                    locked_camera.world_to_screen(framebuffer.size().as_f32(), position.center())
                    && let Some(texture) = self.context.assets.get_modifier(modifier)
                {
                    self.ui.draw_subtexture(
                        Aabb2::point(position),
                        &texture,
                        theme.light,
                        1.0,
                        framebuffer,
                    );
                }
            }

            if !hide_ui && model.is_practice() {
                // Practice mode
                self.util.draw_text(
                    "Practice",
                    vec2(8.2, 4.5).as_r32(),
                    TextRenderOptions::new(0.5)
                        .color(theme.light)
                        .align(vec2(1.0, 0.5)),
                    locked_camera,
                    framebuffer,
                );
            }

            if debug_mode {
                // Debug score
                self.util.draw_text(
                    format!("{:#?}", model.score),
                    vec2(-7.0, 0.0).as_r32(),
                    TextRenderOptions::new(0.7)
                        .color(theme.light)
                        .align(vec2(0.0, 0.5)),
                    locked_camera,
                    framebuffer,
                );
            }
        }

        if !hide_ui && !model.level.showcase {
            // Completion bar
            let bar = ui.completion_bar.position;
            let width = self.pixel_size * 1.0;
            let level_duration = model.level.level.data.last_time();
            let start_t = model.level.start_time as f32 / level_duration as f32;
            let end_t = model
                .level
                .end_time
                .map(|t| t as f32 / level_duration as f32);
            let completion_t = model.current_completion().as_f32();

            // border
            self.ui.draw_outline(bar, width, theme.light, framebuffer);
            // background
            self.ui.fill_quad_width(
                bar,
                width,
                crate::util::with_alpha(theme.dark, 0.5),
                framebuffer,
            );

            // completed fill
            let mut start_x = crate::util::lerp(self.pixel_size * 8.0, bar.width(), start_t)
                - self.pixel_size * 8.0;
            if start_t > 0.0 {
                start_x -= self.pixel_size;
            }
            let mut completed_x =
                crate::util::lerp(self.pixel_size * 8.0, bar.width(), completion_t);
            completed_x = completed_x.max(start_x + self.pixel_size * 8.0);
            self.ui.fill_quad_width(
                Aabb2::from_corners(
                    vec2(bar.min.x + start_x, bar.min.y),
                    vec2(bar.min.x + completed_x, bar.max.y),
                ),
                width,
                crate::util::with_alpha(theme.highlight, 0.5),
                framebuffer,
            );

            // time markers
            let mut tick = |t: R32, end: bool, color| {
                let size = vec2(self.pixel_size, bar.height());
                let mut pos =
                    bar.min.x + crate::util::lerp(self.pixel_size * 8.0, bar.width(), t.as_f32());
                if !end {
                    pos -= self.pixel_size * 8.0;
                }
                let mut pos = Aabb2::point(vec2(pos, bar.center().y)).extend_symmetric(size / 2.0);
                if bar.max.x - pos.max.x < self.pixel_size * 2.0 {
                    pos = pos.translate(vec2(bar.max.x - self.pixel_size * 2.0 - pos.max.x, 0.0));
                }
                self.ui.fill_quad_width(pos, width, color, framebuffer);
            };
            // marker: time started (practice)
            if start_t > 0.0 {
                tick(r32(start_t), false, theme.light);
            }
            if let Some(end_t) = end_t {
                tick(r32(end_t), true, theme.light);
            }
            // marker: time to end (practice)
            // marker: latest attempt (if failed)
            if let Some(score) = model
                .leaderboard
                .get_loaded()
                .local
                .iter()
                .max_by_key(|score| score.score.time)
                && score.score.completion < R32::ONE
            {
                tick(score.score.completion, true, theme.danger);
            }
            // marker: highscore
            if let Some(score) = &model.leaderboard.get_loaded().local_high {
                tick(score.meta.completion, true, theme.highlight);
            }

            // Level duration
            let t = match model.state {
                State::Starting { .. } => 1.0,
                State::Playing => 1.0 - model.play_time.as_f32(),
                State::Lost { .. } => 0.0,
                State::Finished => 0.0,
            };
            let t = t.clamp(0.0, 1.0);
            let color = crate::util::with_alpha(theme.light, t);
            self.ui
                .draw_text_colored(&ui.level_duration, color, framebuffer);
        }

        if !model.level.showcase {
            if ui.score.state.visible {
                self.ui
                    .draw_score(&ui.score, theme, self.font_size * 0.1, framebuffer);
            }
            if ui.leaderboard.state.visible {
                // let theme = self.context.get_options().theme;
                let width = self.font_size * 0.2;

                self.ui.draw_window(
                    &mut self.masked,
                    ui.leaderboard.state.position,
                    Some(ui.leaderboard_head.state.position),
                    width,
                    theme,
                    framebuffer,
                    |framebuffer| {
                        self.ui.draw_leaderboard(
                            ui.detailed_score.id,
                            &ui.leaderboard,
                            theme,
                            self.font_size * 0.1,
                            &mut self.masked2,
                            framebuffer,
                        );
                    },
                );
                self.ui.draw_text(&ui.leaderboard_head, framebuffer);

                // detailed score
                self.ui
                    .draw_score(&ui.detailed_score, theme, self.font_size * 0.1, framebuffer);
            }
        }

        if !model.level.showcase {
            // Options
            if ui.options.open_time.is_above_min() {
                self.ui.draw_options(
                    &mut self.masked,
                    &mut self.dither,
                    &ui.options,
                    game_options,
                    framebuffer,
                );
            } else {
                // Options button
                self.ui.draw_icon(&ui.options.button, theme, framebuffer);
                self.ui.draw_outline(
                    ui.options.button.state.position,
                    self.font_size * 0.1,
                    theme.light,
                    framebuffer,
                );
                // Volume icon
                self.ui.draw_icon(&ui.options.volume, theme, framebuffer);
            }
        }
    }
}
