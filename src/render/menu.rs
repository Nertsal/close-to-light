use ctl_render_core::get_pixel_scale;
use ctl_ui::layout::AreaOps;

use super::{mask::MaskedRender, ui::UiRender, *};

use crate::{
    menu::{MenuState, MenuUI},
    render::dither::DitherRender,
};

pub struct MenuRender {
    context: Context,
    dither_preview: DitherRender,
    masked: MaskedRender,
    masked2: MaskedRender, // TODO: have just one somehow maybe
    ui: UiRender,
    font_size: f32,
}

impl MenuRender {
    pub fn new(context: Context) -> Self {
        Self {
            dither_preview: DitherRender::new_sized(
                &context.geng,
                &context.assets,
                PREVIEW_RESOLUTION,
            ),
            masked: MaskedRender::new(&context.geng, &context.assets, vec2(1, 1)),
            masked2: MaskedRender::new(&context.geng, &context.assets, vec2(1, 1)),
            ui: UiRender::new(context.clone()),
            font_size: 1.0,
            context,
        }
    }

    pub fn draw_ui(&mut self, ui: &MenuUI, state: &MenuState, framebuffer: &mut ugli::Framebuffer) {
        self.masked.update_size(framebuffer.size());
        self.masked2.update_size(framebuffer.size());
        self.font_size = framebuffer.size().y as f32 * 0.04;

        let theme = state.context.get_options().theme;

        // self.ui.draw_icon(&ui.ctl_logo, theme, framebuffer);

        // self.ui
        //     .draw_quad(ui.separator.position, theme.light, framebuffer);

        self.ui.draw_button(&ui.exit, theme, framebuffer);
        self.ui
            .draw_text_colored(&ui.version, theme.light, framebuffer);
        self.ui.draw_button(&ui.practice_button, theme, framebuffer);

        self.draw_levels(ui, state, framebuffer);
        self.draw_play_level(ui, state, framebuffer);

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

        self.draw_leaderboard(ui, state, framebuffer);
        self.ui
            .draw_score(&ui.detailed_score, theme, self.font_size * 0.1, framebuffer);
        self.draw_modifiers(ui, state, framebuffer);

        if ui.options.open_time.is_above_min() {
            self.ui.draw_options(
                &mut self.masked,
                &mut self.dither_preview,
                &ui.options,
                &state.options,
                framebuffer,
            );
        }

        self.draw_practice(ui, state, framebuffer);

        self.draw_explore(ui, state, framebuffer);
        #[cfg(feature = "online")]
        self.draw_sync(ui, state, framebuffer);

        self.ui.draw_item_widget(
            &ui.notifications.discard_all.state,
            &ui.notifications.discard_all.state,
            &ui.notifications.discard_all,
            false,
            self.font_size * 0.1,
            theme,
            framebuffer,
        );
        for notification in ui
            .notifications
            .items
            .iter()
            .chain(&ui.notifications.items_done)
        {
            self.ui.draw_notification(
                notification,
                self.font_size * 0.2,
                theme,
                &mut self.masked,
                framebuffer,
            );
        }

        if let Some(ui) = &ui.confirm {
            self.ui.draw_confirm(
                ui,
                self.font_size * 0.2,
                theme,
                &mut self.masked,
                framebuffer,
            );
        }
    }

    fn draw_practice(
        &mut self,
        ui: &MenuUI,
        state: &MenuState,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let practice = &ui.practice;
        let options = state.context.get_options();
        let theme = options.theme;
        let window = practice.state.position;
        self.ui.draw_window(
            &mut self.masked,
            window,
            None,
            self.font_size * 0.2,
            theme,
            framebuffer,
            |framebuffer| {
                // Title
                self.ui.draw_text(&practice.title, framebuffer);
                self.ui
                    .draw_icon_button(&practice.close, theme, framebuffer);
                self.ui
                    .draw_icon_button(&practice.confirm, theme, framebuffer);

                // Level preview
                if let Some(level_state) = &practice.rendered {
                    self.ui.draw_level(
                        &mut self.dither_preview,
                        level_state,
                        None,
                        &Camera2d {
                            center: vec2::ZERO,
                            rotation: Angle::ZERO,
                            fov: Camera2dFov::Cover {
                                width: 17.778,
                                height: 10.0,
                                scale: 1.0,
                            },
                        },
                        &options,
                        state.real_time,
                    );
                    geng_utils::texture::DrawTexture::new(self.dither_preview.get_buffer())
                        .fit(practice.preview.position, vec2(0.5, 0.5))
                        .draw(&geng::PixelPerfectCamera, &self.context.geng, framebuffer);
                }

                // Separator
                self.ui.draw_quad(
                    practice
                        .preview
                        .position
                        .with_height(self.font_size * 0.1, 1.0),
                    theme.light,
                    framebuffer,
                );

                // Separator
                self.ui.draw_quad(
                    practice
                        .preview
                        .position
                        .with_height(self.font_size * 0.1, 0.0),
                    theme.light,
                    framebuffer,
                );

                // Timeline
                self.ui.draw_quad(
                    practice
                        .timeline
                        .position
                        .with_height(self.font_size * 0.2, 0.5),
                    theme.light,
                    framebuffer,
                );
                self.ui.draw_subtexture(
                    practice.timeline_start.position,
                    &self.context.assets.atlas.timeline_tick_mid(),
                    theme.light,
                    1.0,
                    framebuffer,
                );
                self.ui.draw_subtexture(
                    practice.timeline_end.position,
                    &self.context.assets.atlas.timeline_tick_mid(),
                    theme.light,
                    1.0,
                    framebuffer,
                );
                // Selected area
                self.ui.draw_quad(
                    Aabb2::point(practice.timeline_from.position.center())
                        .extend_right(
                            practice.timeline_to.position.center().x
                                - practice.timeline_from.position.center().x,
                        )
                        .extend_symmetric(vec2(0.0, 0.5 * self.font_size)),
                    crate::util::with_alpha(theme.highlight, 0.8),
                    framebuffer,
                );

                let mut interactive_tick = |state: &ctl_ui::widget::WidgetState, texture| {
                    let a = if state.mouse_left.pressed.is_some() {
                        0.5
                    } else if state.hovered {
                        0.7
                    } else {
                        1.0
                    };
                    self.ui.draw_subtexture(
                        state.position,
                        &texture,
                        theme.highlight.map_rgb(|x| x * a),
                        1.0,
                        framebuffer,
                    );
                };
                // Selection from
                interactive_tick(
                    &practice.timeline_from,
                    self.context.assets.atlas.timeline_tick_big(),
                );
                // Selection to
                interactive_tick(
                    &practice.timeline_to,
                    self.context.assets.atlas.timeline_tick_big(),
                );
                // Current
                self.ui.draw_subtexture(
                    practice.timeline_current.position,
                    &self.context.assets.atlas.timeline_tick_smol(),
                    theme.light,
                    1.0,
                    framebuffer,
                );

                // Current time text
                self.ui
                    .draw_text(&practice.timeline_current_time, framebuffer);
                // Selected area text
                self.ui
                    .draw_text(&practice.timeline_selected_text, framebuffer);
            },
        );
    }

    #[cfg(feature = "online")]
    fn draw_sync(&mut self, ui: &MenuUI, state: &MenuState, framebuffer: &mut ugli::Framebuffer) {
        use crate::ui::layout::AreaOps;

        let Some(sync) = &ui.sync else { return };
        let theme = state.context.get_options().theme;
        let t = crate::util::smoothstep(sync.window.show.time.get_ratio());

        let window = sync.state.position;
        let min_height = self.font_size * 2.0;
        let height = (t * window.height()).max(min_height);

        let window = window.with_height(height, 1.0);
        self.ui.draw_window(
            &mut self.masked,
            window,
            None,
            self.font_size * 0.2,
            theme,
            framebuffer,
            |framebuffer| {
                let hold = sync.hold.position;
                let hold = hold.extend_up(self.font_size * 0.2 - hold.height());
                self.ui.draw_quad(hold, theme.light, framebuffer);

                self.ui.draw_icon(&sync.close.icon, theme, framebuffer);
                self.ui.draw_text(&sync.title, framebuffer);
                self.ui.draw_text(&sync.status, framebuffer);

                self.ui
                    .draw_toggle(&sync.upload, self.font_size * 0.2, theme, framebuffer);
                self.ui
                    .draw_toggle(&sync.discard, self.font_size * 0.2, theme, framebuffer);

                self.ui.draw_text(&sync.response, framebuffer);
            },
        );
    }

    fn draw_levels(&mut self, ui: &MenuUI, state: &MenuState, framebuffer: &mut ugli::Framebuffer) {
        let ui = &ui.level_select;
        let theme = state.context.get_options().theme;

        // Filter tabs
        for tab in [
            &ui.tab_filter_demo,
            &ui.tab_filter_custom,
            &ui.tab_filter_all,
        ] {
            self.ui.draw_radio_button(tab, theme, framebuffer);
            // self.ui.draw_outline(
            //     tab.state.position,
            //     self.font_size * 0.1,
            //     theme.light,
            //     framebuffer,
            // );
        }

        // New level button
        self.ui.draw_icon_button(&ui.tab_new, theme, framebuffer);
        self.ui.draw_outline(
            ui.tab_new
                .icon
                .state
                .position
                .extend_uniform(-self.font_size * 0.1),
            self.font_size * 0.2,
            theme.light,
            framebuffer,
        );

        // Import level button
        self.ui.draw_icon_button(&ui.tab_import, theme, framebuffer);
        self.ui.draw_outline(
            ui.tab_import
                .icon
                .state
                .position
                .extend_uniform(-self.font_size * 0.1),
            self.font_size * 0.2,
            theme.light,
            framebuffer,
        );

        self.ui.draw_window(
            &mut self.masked,
            ui.state.position,
            None,
            self.font_size * 0.5,
            theme,
            framebuffer,
            |framebuffer| {
                let pixel_scale = get_pixel_scale(framebuffer.size());

                self.ui.draw_text(&ui.tab_levels, framebuffer);
                self.ui.draw_text(&ui.tab_diffs, framebuffer);

                let mut masking = self.masked2.start();
                masking.mask_quad(ui.levels_area.position);
                // make space for the grade icon
                masking.mask_quad(ui.diffs_area.position.extend_right(self.font_size * 0.5));

                // Levels
                for level in &ui.levels {
                    let selected = state.switch_level == Some(level.index);
                    self.ui.draw_item_widget(
                        &level.state,
                        &level.iconless_state,
                        &level.text,
                        selected,
                        self.font_size * 0.1,
                        theme,
                        &mut masking.color,
                    );
                    self.ui.draw_icon(&level.edited, theme, &mut masking.color);
                    self.ui.draw_icon(&level.local, theme, &mut masking.color);
                    for (diff, score) in &level.diffs {
                        let score = score.as_ref();
                        let grade = score.map(|score| score.meta.calculate_grade());

                        let mut pp_quad = |pos: Aabb2<f32>, color| {
                            let size = pos.size().map(|x| {
                                let mut x = x as usize;
                                if x % 2 == 1 {
                                    x += 1;
                                }
                                x
                            });
                            let pos = geng_utils::pixel::pixel_perfect_aabb(
                                pos.center(),
                                vec2(0.5, 0.5),
                                size,
                                &geng::PixelPerfectCamera,
                                framebuffer.size().as_f32(),
                            );
                            self.ui.draw_quad(pos, color, &mut masking.color);
                            pos
                        };

                        let outline_color = match grade {
                            Some(ScoreGrade::F) => theme.danger,
                            _ => theme.light,
                        };
                        pp_quad(diff.position, outline_color);

                        let atlas = &self.context.assets.atlas;
                        let tiled_color = match grade {
                            Some(ScoreGrade::F) => Some((theme.danger, atlas.completion_striped())),
                            Some(g) if g < ScoreGrade::S => {
                                Some((theme.highlight, atlas.completion_striped()))
                            }
                            // Some(ScoreGrade::S) => {
                            //     Some((theme.highlight, atlas.completion_striped()))
                            // }
                            Some(ScoreGrade::SS) => {
                                Some((theme.highlight, atlas.completion_plus()))
                            }
                            Some(ScoreGrade::SSS) => {
                                Some((theme.highlight, atlas.completion_plus_plus()))
                            }
                            _ => None,
                        };
                        let bg_color = if tiled_color.is_none() {
                            // solid fill
                            match grade {
                                Some(ScoreGrade::F) => theme.danger,
                                Some(_) => theme.highlight,
                                None => theme.dark,
                            }
                        } else {
                            // tile background
                            match grade {
                                Some(ScoreGrade::F) => theme.dark,
                                Some(g) if g < ScoreGrade::S => theme.dark,
                                _ => theme.light,
                            }
                        };

                        let mut fill = pp_quad(
                            diff.position.extend_uniform(-diff.position.height() * 0.2),
                            bg_color,
                        );

                        if let Some((color, texture)) = tiled_color {
                            self.ui.util.draw_tiled(
                                fill,
                                color,
                                &texture,
                                pixel_scale,
                                &geng::PixelPerfectCamera,
                                &mut masking.color,
                            );
                        }

                        if let Some(ScoreGrade::F) = grade {
                            // render fill partway to show completion
                            let t = score.map_or(0.0, |score| score.meta.completion.as_f32());
                            let complete_width = (fill.width() * t)
                                .min(fill.width() - 4.0 * pixel_scale)
                                .floor();
                            if complete_width >= 2.0 * pixel_scale {
                                let completed = fill.cut_left(complete_width);
                                self.ui.util.draw_tiled(
                                    completed,
                                    theme.highlight,
                                    &atlas.completion_striped(),
                                    pixel_scale,
                                    &geng::PixelPerfectCamera,
                                    &mut masking.color,
                                );
                            }
                        }
                    }
                    self.ui.draw_outline(
                        level.state.position,
                        self.font_size * 0.1,
                        theme.light,
                        &mut masking.color,
                    );
                }

                // Difficulties
                for diff in &ui.diffs {
                    self.ui.draw_icon(&diff.edited, theme, &mut masking.color);
                    self.ui.draw_icon(&diff.local, theme, &mut masking.color);
                    let selected = state.switch_diff == Some(diff.index);
                    self.ui.draw_item_widget(
                        &diff.state,
                        &diff.iconless_state,
                        &diff.text,
                        selected,
                        self.font_size * 0.1,
                        theme,
                        &mut masking.color,
                    );
                    self.ui.draw_outline(
                        diff.state.position,
                        self.font_size * 0.1,
                        theme.light,
                        &mut masking.color,
                    );

                    self.ui.draw_icon(&diff.grade, theme, &mut masking.color);
                }

                self.masked2
                    .draw(ugli::DrawParameters::default(), framebuffer);

                // Difficulty status/hint text
                self.ui.draw_text(&ui.no_level_selected, framebuffer);
                self.ui.draw_text(&ui.no_diffs, framebuffer);

                self.ui
                    .draw_quad(ui.separator_level.position, theme.light, framebuffer);
                self.ui
                    .draw_quad(ui.separator_diff.position, theme.light, framebuffer);
            },
        );

        // Level context menu
        for level in &ui.levels {
            self.draw_item_menu(&level.menu, theme, framebuffer);
        }

        // Diff context menu
        for diff in &ui.diffs {
            self.draw_item_menu(&diff.menu, theme, framebuffer);
        }

        // Tooltip
        if ui.tooltip.state.visible {
            self.ui.fill_quad_width(
                ui.tooltip.state.position,
                self.font_size * 0.1,
                theme.dark,
                framebuffer,
            );
            self.ui.draw_text(&ui.tooltip, framebuffer);
            self.ui.draw_outline(
                ui.tooltip.state.position,
                self.font_size * 0.1,
                theme.light,
                framebuffer,
            );
        }
    }

    fn draw_play_level(
        &mut self,
        ui: &MenuUI,
        state: &MenuState,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let ui = &ui.play_level;
        let theme = state.context.get_options().theme;

        self.ui.draw_text(&ui.music, framebuffer);
        self.ui.draw_text(&ui.music_author, framebuffer);
        if ui.music_original.state.visible {
            let pos = ui
                .music_original
                .state
                .position
                .extend_uniform(self.font_size * 0.1);
            self.ui.fill_quad(pos, theme.light, framebuffer);
            self.ui
                .draw_text_colored(&ui.music_original, theme.dark, framebuffer);
        }
        if ui.music_featured.state.visible {
            let pos = ui
                .music_featured
                .state
                .position
                .extend_uniform(self.font_size * 0.1);
            self.ui.fill_quad(pos, theme.light, framebuffer);
            self.ui
                .draw_text_colored(&ui.music_featured, theme.dark, framebuffer);
        }
        self.ui
            .draw_text_colored(&ui.difficulty, theme.highlight, framebuffer);
        self.ui
            .draw_text_colored(&ui.mappers, theme.highlight, framebuffer);
    }

    fn draw_modifiers(
        &mut self,
        ui: &MenuUI,
        state: &MenuState,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let ui = &ui.modifiers;
        let theme = state.context.get_options().theme;
        let width = self.font_size * 0.2;

        let danger_theme = Theme {
            light: theme.danger,
            ..theme
        };

        for icon in &ui.active_mods {
            self.ui.draw_icon(icon, danger_theme, framebuffer);
        }

        if !ui.body.visible {
            self.ui
                .draw_outline(ui.head.state.position, width, theme.danger, framebuffer);
            self.ui
                .draw_text_colored(&ui.head, theme.danger, framebuffer);
        } else {
            let theme = danger_theme;
            self.ui.draw_window(
                &mut self.masked,
                ui.body.position,
                Some(ui.head.state.position),
                width,
                theme,
                framebuffer,
                |framebuffer| {
                    for widget in ui.mods.iter().flatten() {
                        let state = &widget.state;
                        if !state.visible {
                            continue;
                        }

                        let (bg_color, fg_color) = if widget.selected {
                            (theme.light, theme.dark)
                        } else {
                            (theme.dark, theme.light)
                        };

                        let width = self.font_size * 0.1;
                        let shrink = if state.hovered && widget.selected {
                            width
                        } else {
                            0.0
                        } + self.font_size * 0.1;
                        let pos = state.position.extend_uniform(-shrink);
                        self.ui
                            .draw_quad(pos.extend_uniform(-width), bg_color, framebuffer);
                        if state.hovered || widget.selected {
                            self.ui.draw_outline(pos, width, theme.light, framebuffer);
                        }
                        self.ui.util.draw_text(
                            &widget.text.text,
                            geng_utils::layout::aabb_pos(
                                widget.text.state.position,
                                widget.text.options.align,
                            ),
                            widget.text.options.color(fg_color),
                            &geng::PixelPerfectCamera,
                            framebuffer,
                        );
                        let mut theme = theme;
                        theme.light = fg_color;
                        theme.dark = bg_color;
                        self.ui.draw_icon(&widget.icon, theme, framebuffer);
                    }
                    self.ui
                        .draw_text_colored(&ui.score_multiplier, theme.light, framebuffer);
                    self.ui
                        .draw_quad(ui.separator.position, theme.light, framebuffer);
                    for line in &ui.description {
                        self.ui.draw_text_colored(line, theme.light, framebuffer);
                    }
                },
            );
            self.ui
                .draw_text_colored(&ui.head, theme.danger, framebuffer);
        }
    }

    fn draw_explore(
        &mut self,
        ui: &MenuUI,
        state: &MenuState,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let ui = &ui.explore;
        if !ui.state.visible {
            return;
        };

        let theme = state.context.get_options().theme;

        let width = 12.0;
        let explore = ui.state.position;

        self.ui.draw_window(
            &mut self.masked,
            explore,
            None,
            width,
            theme,
            framebuffer,
            |framebuffer| {
                self.ui.draw_icon(&ui.reload.icon, theme, framebuffer);
                self.ui.draw_icon(&ui.close.icon, theme, framebuffer);

                let mut mask = self.masked2.start();

                if ui.levels.state.visible {
                    mask.mask_quad(ui.levels.items_state.position);
                    self.ui.draw_text(&ui.levels.status, &mut mask.color);
                    for item in &ui.levels.items {
                        self.ui
                            .draw_icon_button(&item.download, theme, &mut mask.color);
                        self.ui.draw_icon(&item.downloading, theme, &mut mask.color);
                        self.ui.draw_icon(&item.goto.icon, theme, &mut mask.color);
                        self.ui
                            .draw_icon(&item.play_music.icon, theme, &mut mask.color);
                        self.ui
                            .draw_icon(&item.pause_music.icon, theme, &mut mask.color);
                        self.ui.draw_text(&item.name, &mut mask.color);
                        self.ui.draw_text(&item.author, &mut mask.color);
                        self.ui.draw_outline(
                            item.state.position,
                            self.font_size * 0.2,
                            theme.light,
                            &mut mask.color,
                        );
                    }
                }

                self.masked2.draw(draw_parameters(), framebuffer);
            },
        );
    }

    fn draw_leaderboard(
        &mut self,
        ui: &MenuUI,
        state: &MenuState,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        if !ui.leaderboard.state.visible {
            return;
        };

        let theme = state.context.get_options().theme;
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
    }

    fn draw_item_menu(
        &mut self,
        menu: &crate::menu::ItemMenuWidget,
        theme: Theme,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        if !menu.state.visible {
            return;
        }

        let position = menu.state.position;
        let t = menu.window.show.time.get_ratio();
        let t = crate::util::smoothstep(t);
        let position = position.extend_down(-position.height() * (1.0 - t));
        if position.height() < 1.0 {
            return;
        }

        let outline_width = self.font_size * 0.2;
        self.ui.draw_window(
            &mut self.masked,
            position,
            None,
            outline_width,
            theme,
            framebuffer,
            |framebuffer| {
                self.ui.draw_icon(&menu.sync.icon, theme, framebuffer);
                self.ui.draw_icon(&menu.edit.icon, theme, framebuffer);
                self.ui.draw_icon(&menu.delete.icon, theme, framebuffer);
            },
        );
    }
}
