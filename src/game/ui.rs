use super::*;

use crate::game::ui::layout::AreaOps;
pub use crate::ui::{layout, widget::*, *};

pub struct GameUI {
    pub options: OptionsButtonWidget,
    pub leaderboard_head: TextWidget,
    pub leaderboard: LeaderboardWidget,
    pub detailed_score: ScoreWidget,
    pub score: ScoreWidget,
    pub pause: PauseWidget,
    pub level_duration: TextWidget,
    pub completion_bar: WidgetState,

    pub restart: IconWidget,
    pub restart_timer: Bounded<FloatTime>,
    pub quit: IconWidget,
    pub quit_timer: Bounded<FloatTime>,
}

impl GameUI {
    pub fn new(context: &Context) -> Self {
        let assets = &context.assets;
        let mut leaderboard = LeaderboardWidget::new(assets, true, context.local.is_online());
        leaderboard.pin.hide();
        leaderboard.reload.hide();
        Self {
            options: OptionsButtonWidget::new(context, 0.25),
            leaderboard_head: TextWidget::new("Leaderboard").rotated(Angle::from_degrees(90.0)),
            leaderboard,
            detailed_score: ScoreWidget::new(assets),
            score: ScoreWidget::new(assets),
            pause: PauseWidget::new(),
            level_duration: TextWidget::new("00:00").aligned(vec2(1.0, 0.0)),
            completion_bar: WidgetState::new(),

            restart: IconWidget::new(assets.atlas.circle_outline()).colored(ThemeColor::Danger),
            restart_timer: Bounded::new_zero(r32(super::HOLD_RESTART_DURATION)),
            quit: IconWidget::new(assets.atlas.circle_outline()),
            quit_timer: Bounded::new_zero(r32(super::HOLD_RESTART_DURATION)),
        }
    }

    pub fn layout(
        &mut self,
        model: &mut Model,
        screen: Aabb2<f32>,
        context: &mut UiContext,
        state: &mut GameOptions,
    ) -> bool {
        // Fix aspect
        let original_screen = screen;
        let screen = layout::fit_aabb(vec2(16.0, 9.0), screen, vec2::splat(0.5));

        let layout_size = screen.height() * 0.03;

        context.screen = screen;
        context.pixel_size = ctl_render_core::get_pixel_scale(screen.size().map(|x| x as usize));
        context.layout_size = layout_size;
        context.font_size = screen.height() * 0.05;

        {
            // Completion bar
            let pos = screen
                .align_aabb(
                    vec2(screen.width() - layout_size * 2.0, context.pixel_size * 8.0),
                    vec2(0.5, 0.0),
                )
                .translate(vec2(0.0, context.pixel_size * 4.0));
            self.completion_bar.update(pos, context);

            // Level duration
            let pos = Aabb2::point(pos.top_right() + vec2(-1.0, 2.0) * context.pixel_size)
                .extend_up(0.75 * context.font_size)
                .extend_left(5.0 * context.font_size);
            self.level_duration.update(pos, context);
            let duration = time_to_seconds(model.level.level.data.last_time()).as_f32();
            let m = (duration / 60.0).floor();
            let s = (duration - m * 60.0).floor();
            self.level_duration.text = format!("{:02}:{:02}", m, s).into();
        }

        {
            // Pause menu
            let size = vec2(6.0, 7.0) * context.font_size;
            let slide = (size.y + screen.size().y) / 2.0 + context.font_size;
            let t = crate::util::smoothstep(self.pause.window.show.time.get_ratio());
            let pos = screen
                .align_aabb(size, vec2(0.5, 0.5))
                .translate(vec2(0.0, slide * (1.0 - t)));
            self.pause.update(pos, context);
        }

        {
            // Options
            let t = match model.state {
                State::Starting { .. } | State::Playing => 0.0,
                State::Lost { .. } | State::Finished => model.switch_time.as_f32() / 1.0,
            };
            let t = crate::util::smoothstep(1.0 - t.clamp(0.0, 1.0));
            let offset = vec2(
                0.0,
                original_screen.max.y - screen.max.y + 4.0 * layout_size,
            ) * t;
            let options = screen
                .extend_positive(-vec2(2.0, 0.5) * layout_size)
                .translate(offset);
            self.options
                .update(options, &mut context.scale_font(0.06 / 0.05), state);
            context.update_focus(self.options.options.state.hovered);
        }

        // Margin
        let mut main = screen.extend_uniform(-layout_size * 2.0);

        // Restart and quit icon
        let restart = main.align_aabb(vec2(1.0, 1.0) * context.font_size, vec2(0.5, 0.0));
        self.restart.update(restart, context);
        self.quit.update(restart, context);

        // Logo
        let _ctl_logo = main.cut_top(layout_size * 4.0);
        // update!(self.ctl_logo, ctl_logo);
        let main = main.extend_up(-layout_size * 3.0);

        if let State::Lost { .. } | State::Finished = model.state {
            self.leaderboard.show();
            self.score.show();

            // Leaderboard
            {
                let main = screen;

                let size = vec2(layout_size * 22.0, main.height() - layout_size * 6.0);
                let head_size = vec2(context.font_size, layout_size * 8.0);
                let pos = main.align_pos(vec2(1.0, 0.5));

                let t = (model.switch_time.as_f32() / 1.0).clamp(0.0, 1.0);
                let t = crate::util::smoothstep(1.0 - t);
                let offset = vec2(head_size.x, 0.0) * t;

                let hover_t = self.leaderboard.window.show.time.get_ratio();
                let hover_t = crate::util::smoothstep(hover_t);

                let slide =
                    vec2(-1.0, 0.0) * (hover_t * (size.x + layout_size * 2.0) + head_size.x);

                let up = 0.4;
                let leaderboard = Aabb2::point(pos + vec2(head_size.x, 0.0) + slide + offset)
                    .extend_right(size.x)
                    .extend_up(size.y * up)
                    .extend_down(size.y * (1.0 - up));
                let leaderboard_head = Aabb2::point(pos + slide + offset)
                    .extend_right(head_size.x)
                    .extend_symmetric(vec2(0.0, head_size.y) / 2.0);

                let mut detail_score = None;
                self.leaderboard.update_state(&model.leaderboard);
                self.leaderboard
                    .update(leaderboard, context, &mut detail_score);
                if !self.leaderboard.window.show.going_up {
                    self.detailed_score.window.request = Some(WidgetRequest::Close);
                    if self.detailed_score.window.show.time.is_min() {
                        self.detailed_score.id = None;
                    }
                }
                self.leaderboard_head.update(leaderboard_head, context);
                context.update_focus(self.leaderboard.state.hovered);
                if let Some((id, score)) = detail_score {
                    let loaded = model.leaderboard.get_loaded();
                    self.detailed_score.update_state(
                        Some(id),
                        score,
                        &loaded.music,
                        &loaded.level,
                        false,
                    );
                    self.detailed_score.window.request = Some(WidgetRequest::Open);
                }

                let hover = self.leaderboard.state.hovered || self.leaderboard_head.state.hovered;
                self.leaderboard.window.layout(
                    hover,
                    context.cursor.position.x < leaderboard.min.x && !hover,
                );
            }

            // Score
            {
                let width = layout_size * 13.0;
                let height = layout_size * 21.5;

                let score = Aabb2::point(main.bottom_right() + vec2(0.0, 2.0) * layout_size)
                    .extend_left(width)
                    .extend_down(height);

                let t = (model.switch_time.as_f32() / 2.5).clamp(0.0, 1.0);
                let t = crate::util::smoothstep(1.0 - t);
                let offset = main.height() + screen.height() * t;

                let score = score.translate(vec2(-layout_size * 7.0, offset));
                let meta = ctl_core::score::ScoreMeta::new(
                    model.level.config.modifiers.clone(),
                    model.level.config.health.clone(),
                    model.score.clone(),
                    model.current_completion(),
                );
                self.score.update_state(
                    None,
                    ctl_local::SavedScore {
                        user: model.leaderboard.get().user(),
                        score: meta.score.calculated.combined,
                        meta,
                    },
                    &model
                        .level
                        .group
                        .music
                        .as_ref()
                        .map(|music| music.meta.clone())
                        .unwrap_or_default(),
                    &model.level.level.meta,
                    model.is_practice(),
                );
                self.score.update(score, context);
                context.update_focus(self.score.state.hovered);
            }

            // Detailed score
            {
                let size = vec2(13.0, 21.5) * context.layout_size;

                let score = Aabb2::point(main.bottom_right() + vec2(-26.0, 2.0) * layout_size)
                    .extend_left(size.x)
                    .extend_down(size.y);

                let t = self.detailed_score.window.show.time.get_ratio();
                let t = crate::util::smoothstep(1.0 - t);
                let offset = main.height() + screen.height() * t;

                let score = score.translate(vec2(0.0, offset));
                self.detailed_score.update(score, context);
                context.update_focus(self.detailed_score.state.hovered);
            }
        } else {
            self.leaderboard.hide();
            self.score.hide();
        }

        !context.can_focus()
    }
}
