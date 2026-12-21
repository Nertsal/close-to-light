mod ui;

pub use self::ui::*;

use super::*;

use crate::{
    render::{THEME, mask::MaskedRender, menu::MenuRender, post::PostRender},
    ui::{ShowTime, UiContext, WidgetRequest, widget::ConfirmPopup},
};

use ctl_core::score::{ScoreCategory, ScoreMeta};
use ctl_local::{Leaderboard, LeaderboardStatus};
use ctl_logic::PlayGroup;

const LEVEL_SWITCH_TIME: f32 = 0.5;
const DIFF_SWITCH_TIME: f32 = 0.5;

#[derive(Debug)]
pub enum ConfirmAction {
    /// Just a message for the player.
    #[allow(dead_code)]
    Noop,
    DeleteGroup(Index),
    DeleteLevel(Index, usize),
    #[cfg(feature = "online")]
    SyncDiscard,
    #[cfg(feature = "online")]
    DownloadRecommended,
    #[cfg(feature = "online")]
    SyncUpload,
    #[cfg(feature = "editor")]
    CreateLevel,
}

pub struct LevelMenu {
    context: Context,
    transition: Option<geng::state::Transition>,
    level_showcase: bool,

    render: MenuRender,
    util: UtilRender,
    dither: DitherRender,
    masked: MaskedRender,
    post: PostRender,

    framebuffer_size: vec2<usize>,
    last_delta_time: FloatTime,
    active_touch: Option<u64>,

    ui: MenuUI,
    ui_focused: bool,
    ui_context: UiContext,

    camera: Camera2d,
    state: MenuState,
    play_button: HoverButton,
    /// Button that was used to transition into the menu.
    transition_button: Option<HoverButton>,
}

pub struct MenuState {
    pub context: Context,
    pub interpolation_cache: InterpolationCache,
    pub leaderboard: Leaderboard,
    pub options: GameOptions,
    pub player: Player,
    pub config: LevelConfig,
    pub real_time: FloatTime,
    /// Exit (pop) state next frame if `true`.
    pub exit: bool,

    pub confirm_popup: Option<ConfirmPopup<ConfirmAction>>,

    /// Currently showing level.
    pub selected_level: Option<ShowTime<Index>>,
    /// Currently showing difficulty of the active level.
    pub selected_diff: Option<ShowTime<usize>>,

    /// The last level that was selected before the most recent animation.
    pub last_selected_level: Option<Index>,
    /// Switch to the level after current one finishes its animation.
    pub switch_level: Option<Index>,
    /// Switch to the difficulty of the active level after current one finishes its animation.
    pub switch_diff: Option<usize>,

    /// Whether to open a (group, level) in the editor.
    pub edit_level: Option<(Index, Option<usize>)>,
    /// Whether to start a practice section.
    pub practice_section: Option<(Time, Time)>,

    /// List of notifications to be consumed and transferred to UI.
    pub notifications: Vec<String>,
}

impl MenuState {
    fn get_category(&self) -> ScoreCategory {
        let mods = self.config.modifiers.clone();
        let health = self.config.health.clone();
        ScoreCategory::new(mods, health)
    }

    fn update_board_meta(&mut self) {
        let category = self.get_category();
        self.leaderboard.get_mut().change_category(category);
    }

    fn select_level(&mut self, group: Index) {
        self.switch_level = Some(group);
        if self
            .selected_level
            .as_ref()
            .is_none_or(|selected| selected.data != group)
        {
            self.switch_diff = None;
        }
    }

    fn select_difficulty(&mut self, level: usize) {
        self.switch_diff = Some(level);
    }

    #[cfg(feature = "editor")]
    fn edit_level(&mut self, group: Index, level: Option<usize>) {
        self.edit_level = Some((group, level));
    }

    #[cfg(feature = "editor")]
    fn new_group(&mut self) {
        self.switch_level = None; // Deselect group
        let local = &self.context.local;
        let group_index = local.new_group();
        self.edit_level(group_index, None);
    }

    #[cfg(not(feature = "editor"))]
    pub fn editor_not_available(&mut self) {
        self.popup_confirm_custom(
            ConfirmAction::Noop,
            "Oops!",
            "The editor is not available yet\nbut it is coming soon!",
            "Ok",
            ThemeColor::Light,
            "Fine",
        );
    }

    /// Create a popup window with a message for the given action.
    pub fn popup_confirm(
        &mut self,
        action: ConfirmAction,
        message: impl Into<Name>,
        confirm: impl Into<Name>,
        confirm_color: ThemeColor,
        discard: impl Into<Name>,
    ) {
        self.confirm_popup = Some(ConfirmPopup {
            action,
            title: "Are you sure?".into(),
            message: message.into(),
            confirm_text: confirm.into(),
            confirm_color,
            discard_text: discard.into(),
        });
    }

    /// Create a popup window with a title and message for the given action.
    pub fn popup_confirm_custom(
        &mut self,
        action: ConfirmAction,
        title: impl Into<Name>,
        message: impl Into<Name>,
        confirm: impl Into<Name>,
        confirm_color: ThemeColor,
        discard: impl Into<Name>,
    ) {
        self.confirm_popup = Some(ConfirmPopup {
            action,
            title: title.into(),
            message: message.into(),
            confirm_text: confirm.into(),
            confirm_color,
            discard_text: discard.into(),
        });
    }

    /// Confirm the popup action and execute it.
    pub fn confirm_action(&mut self, #[allow(unused_variables)] ui: &mut MenuUI) {
        let Some(popup) = self.confirm_popup.take() else {
            return;
        };
        match popup.action {
            ConfirmAction::Noop => {}
            ConfirmAction::DeleteGroup(index) => self.context.local.delete_group(index),
            ConfirmAction::DeleteLevel(group, level) => {
                self.context.local.delete_level(group, level)
            }
            #[cfg(feature = "online")]
            ConfirmAction::SyncDiscard => {
                if let Some(sync) = &mut ui.sync
                    && let Some(client) = self.leaderboard.get().client.clone()
                {
                    sync.discard_changes(client);
                }
            }
            #[cfg(feature = "online")]
            ConfirmAction::SyncUpload => {
                if let Some(sync) = &mut ui.sync
                    && let Some(client) = self.leaderboard.get().client.clone()
                {
                    sync.upload(client);
                }
            }
            #[cfg(feature = "online")]
            ConfirmAction::DownloadRecommended => {
                self.context.local.download_recommended();
                self.notifications
                    .push("Please wait while the levels are being downloaded".into());
            }
            #[cfg(feature = "editor")]
            ConfirmAction::CreateLevel => {
                // Switch to custom view so the new level is visible
                if let LevelsFilter::Official = ui.level_select.active_filter {
                    ui.level_select.active_filter = LevelsFilter::Custom;
                }
                self.new_group();
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn import_level(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("ctz (level)", &["ctz"])
            .set_can_create_directories(false)
            .pick_file()
        {
            self.context.local.load_group(path, true);
        }
    }

    fn get_active_level(&self) -> Option<(PlayGroup, usize, LevelFull)> {
        let local = self.context.local.inner.borrow();

        let group_index = self.switch_level?;
        let group = local.groups.get(group_index)?;

        let music = group.local.music.clone();

        let level_index = self.switch_diff?;
        let level = group.local.data.levels.get(level_index)?;
        let meta = group.local.meta.levels.get(level_index)?;

        let group = PlayGroup {
            music,
            group_index,
            cached: Rc::clone(group),
        };

        Some((
            group,
            level_index,
            LevelFull {
                meta: meta.clone(),
                data: Rc::clone(level),
            },
        ))
    }
}

impl LevelMenu {
    pub fn new(
        context: Context,
        leaderboard: Leaderboard,
        transition_button: Option<HoverButton>,
        cursor_position: Option<vec2<f32>>,
        level_showcase: bool,
    ) -> Self {
        let player = Player::new(
            Collider::new(vec2::ZERO, Shape::Circle { radius: r32(0.1) }),
            r32(0.0),
        );

        let mut state = Self {
            render: MenuRender::new(context.clone()),
            util: UtilRender::new(context.clone()),
            dither: DitherRender::new(&context.geng, &context.assets),
            masked: MaskedRender::new(&context.geng, &context.assets, vec2(1, 1)),
            post: PostRender::new(&context),

            framebuffer_size: vec2(1, 1),
            last_delta_time: FloatTime::ONE,
            active_touch: None,

            ui: MenuUI::new(context.clone()),
            ui_focused: false,
            ui_context: UiContext::new(context.clone()),

            camera: Camera2d {
                center: vec2::ZERO,
                rotation: Angle::ZERO,
                fov: Camera2dFov::Cover {
                    width: 17.778,
                    height: 10.0,
                    scale: 1.0,
                },
            },
            state: MenuState {
                options: GameOptions::new(context.clone(), leaderboard.clone()),
                context: context.clone(),
                interpolation_cache: InterpolationCache::new(),
                leaderboard,
                player,
                config: LevelConfig::default(),
                real_time: FloatTime::ZERO,
                exit: false,

                confirm_popup: None,

                selected_level: None,
                selected_diff: None,

                last_selected_level: None,
                switch_level: None,
                switch_diff: None,

                edit_level: None,
                practice_section: None,

                notifications: Vec::new(),
            },
            play_button: HoverButton::new(
                Collider {
                    position: vec2(4.5, -0.5).as_r32(),
                    rotation: Angle::ZERO,
                    shape: Shape::Circle { radius: r32(0.8) },
                },
                1.5,
            ),
            transition_button,

            context,
            transition: None,
            level_showcase,
        };

        #[cfg(feature = "online")]
        if state.context.local.inner.borrow().groups.is_empty() {
            state.state.popup_confirm_custom(
                ConfirmAction::DownloadRecommended,
                "Download recommended levels?",
                "",
                "",
                ThemeColor::Light,
                "",
            );
        }

        if let Some(pos) = cursor_position {
            state.ui_context.cursor.cursor_move(pos);
        }

        state
    }

    fn play_level(&mut self) {
        let Some((group, level_index, level)) = self.state.get_active_level() else {
            log::error!("Trying to play a level, but there is no active level");
            return;
        };

        self.context.music.stop();
        self.ui_context.cursor.reset();
        let transition_button = self.play_button.clone();
        self.play_button.reset();

        let future = {
            let context = self.context.clone();
            let leaderboard = self.state.leaderboard.clone();
            let config = self.state.config.clone();
            let practice = self.state.practice_section.take();
            let showcase = self.level_showcase;

            async move {
                let level = ctl_logic::PlayLevel {
                    music_offset: group.cached.local.data.music_offset,
                    group,
                    level_index,
                    level: level.clone(),
                    config,
                    editor: false,
                    start_time: practice.map_or(Time::ZERO, |(s, _)| s),
                    end_time: practice.map(|(_, e)| e),
                    transition_button: Some(transition_button),
                    showcase,
                };
                crate::game::Game::new(context, level, leaderboard)
            }
        };
        self.transition = Some(geng::state::Transition::Push(Box::new(
            geng::LoadingScreen::new(
                &self.context.geng,
                geng::EmptyLoadingScreen::new(&self.context.geng),
                future,
            ),
        )));
        // Queue leaderboard fetch when coming back
        self.state.leaderboard.get_mut().status = LeaderboardStatus::None;
    }

    fn update_active_level(&mut self, delta_time: FloatTime) {
        let delta_time = delta_time.as_f32();
        if let Some(current_level) = &mut self.state.selected_level {
            if let Some(switch_level) = self.state.switch_level {
                if current_level.data != switch_level {
                    // Change level first
                    self.state.switch_diff = None;
                    // if self.state.show_level.is_some() {
                    //     return;
                    // }

                    current_level.time.change(-delta_time);
                    current_level.going_up = false;

                    if current_level.time.is_min() {
                        // Switch
                        current_level.data = switch_level;
                    }
                } else {
                    current_level.time.change(delta_time);
                    current_level.going_up = true;
                    if current_level.time.is_max() {
                        self.state.last_selected_level = Some(switch_level);
                    }
                }
            } else {
                current_level.time.change(-delta_time);
                current_level.going_up = false;

                if current_level.time.is_min() {
                    // Remove
                    self.state.selected_level = None;
                    self.state.selected_diff = None;
                    self.state.last_selected_level = None;
                }
            }
        } else if let Some(level) = self.state.switch_level {
            self.state.selected_level = Some(ShowTime {
                data: level,
                time: Bounded::new_zero(LEVEL_SWITCH_TIME),
                going_up: true,
            });
        }
    }

    fn update_active_diff(&mut self, delta_time: FloatTime) {
        let delta_time = delta_time.as_f32();
        if let Some(current_diff) = &mut self.state.selected_diff {
            if let Some(switch_diff) = self.state.switch_diff {
                if current_diff.data != switch_diff {
                    // self.state.show_leaderboard.going_up = false; // Hide leaderboard
                    current_diff.time.change(-delta_time);
                    current_diff.going_up = false;

                    if current_diff.time.is_min() {
                        // Switch
                        current_diff.data = switch_diff;
                    }
                } else {
                    current_diff.time.change(delta_time);
                    current_diff.going_up = true;
                }
            } else {
                // self.state.level_up = false;
                current_diff.time.change(-delta_time);
                current_diff.going_up = false;

                if current_diff.time.is_min() {
                    // Remove
                    self.state.selected_diff = None;
                }
            }
        } else if let Some(diff) = self.state.switch_diff {
            self.state.selected_diff = Some(ShowTime {
                data: diff,
                time: Bounded::new_zero(DIFF_SWITCH_TIME),
                going_up: true,
            });
        }

        // Immediately leaderboard if it's open and on a different level
        if self.ui.leaderboard.window.show.time.is_above_min()
            && let Some((_, _, level)) = self.state.get_active_level()
        {
            let board = self.state.leaderboard.get_loaded();
            let loaded = &board.level;
            if loaded.id != level.meta.id || loaded.id == 0 && loaded.hash != level.meta.hash {
                drop(board);
                self.fetch_leaderboard();
            }
        }
    }

    fn fetch_leaderboard(&mut self) {
        let category = self.state.get_category();
        if let Some((group, _, level)) = self.state.get_active_level() {
            let score = Score::new(category.mods.multiplier());
            let meta = ScoreMeta::new_category(category, score, R32::ZERO);
            self.state.leaderboard.get_mut().reload_submit(
                None,
                false,
                group
                    .music
                    .as_ref()
                    .map(|music| music.meta.clone())
                    .unwrap_or_default(),
                level.meta.clone(),
                meta,
            );
        }
    }

    fn update_leaderboard(&mut self) {
        if let Some(req) = self.ui.leaderboard.window.last_request.take() {
            match req {
                WidgetRequest::Open | WidgetRequest::Reload => {
                    self.fetch_leaderboard();
                }
                WidgetRequest::Close => {}
            }
        }
    }
}

impl geng::State for LevelMenu {
    fn transition(&mut self) -> Option<geng::state::Transition> {
        let mut transition = self.transition.take();

        if transition.is_none() && self.state.exit {
            transition = Some(geng::state::Transition::Pop);
        }

        if transition.is_some() {
            self.context.music.stop();
        }
        transition
    }

    fn draw(&mut self, framebuffer: &mut ugli::Framebuffer) {
        self.framebuffer_size = framebuffer.size();
        let options = self.context.get_options();
        let theme = options.theme;
        ugli::clear(framebuffer, Some(theme.dark), None, None);
        self.masked.update_size(framebuffer.size());

        let buffer = &mut self.post.begin(framebuffer.size(), theme.dark);

        self.dither.set_noise(1.0);
        let mut dither_buffer = self.dither.start();

        let fading = self.play_button.is_fading();

        if !fading || self.play_button.is_fading() {
            let play_time = r32(self
                .state
                .selected_diff
                .as_ref()
                .map_or(0.0, |show| show.time.get_ratio()));
            let scale = crate::util::smoothstep(play_time);
            let mut button = self.play_button.clone();
            button.base_collider = button
                .base_collider
                .transformed(TransformLight::scale(scale));
            self.util.draw_button(
                &button,
                "PLAY",
                &crate::render::THEME,
                &self.camera,
                &mut dither_buffer,
            );
        }

        self.dither.finish(self.state.real_time, &theme);

        geng_utils::texture::DrawTexture::new(self.dither.get_buffer())
            .fit_screen(vec2(0.5, 0.5), buffer)
            .draw(&geng::PixelPerfectCamera, &self.context.geng, buffer);

        if !fading {
            let mut masked = self.masked.start();

            if let Some(show_level) = &self.state.selected_level {
                let mut t = show_level.time.get_ratio();
                // if let Some(show_diff) = &self.state.selected_diff {
                //     t = t.min(1.0 - show_diff.time.get_ratio());
                // }
                t = t.min(1.0 - self.ui.modifiers.t);
                t = crate::util::smoothstep(t);
                let discretization = 5.0;
                t = (t * discretization).round() / discretization;
                self.util.draw_text(
                    "Select a difficulty\n<-",
                    self.play_button.base_collider.position,
                    TextRenderOptions::new(0.4).color(crate::util::with_alpha(theme.light, t)),
                    &self.camera,
                    &mut masked.color,
                );
            }

            self.ui_focused = self.ui.layout(
                &mut self.state,
                Aabb2::ZERO.extend_positive(buffer.size().as_f32()),
                &mut self.ui_context,
            );
            self.render
                .draw_ui(&self.ui, &self.state, &mut masked.color);

            masked.mask_quad(self.ui.screen.position);

            let pixelated = false;

            if pixelated {
                self.dither.set_noise(0.0);
                let mut dither = self.dither.start();

                self.masked.draw(
                    ugli::DrawParameters {
                        blend_mode: Some(ugli::BlendMode::straight_alpha()),
                        ..default()
                    },
                    &mut dither,
                );

                // self.dither.finish(
                //     self.time,
                //     &Theme {
                //         dark: Color::TRANSPARENT_BLACK,
                //         ..self.state.options.theme
                //     },
                // );

                geng_utils::texture::DrawTexture::new(self.dither.get_buffer())
                    .fit_screen(vec2(0.5, 0.5), buffer)
                    .draw(&geng::PixelPerfectCamera, &self.context.geng, buffer);
            } else {
                self.masked.draw(
                    ugli::DrawParameters {
                        blend_mode: Some(ugli::BlendMode::straight_alpha()),
                        ..default()
                    },
                    buffer,
                );
            };
        }

        let mut dither_buffer = self.dither.start();

        if !fading {
            // UI lights
            let mut draw_light = |light: &SelectLightUi| {
                let light_pos = (vec2(light.pos_x, light.light_y.current)
                    - self.ui.screen.position.bottom_left())
                    / self.ui.screen.position.size()
                    * dither_buffer.size().as_f32();
                let light_pos = self
                    .camera
                    .screen_to_world(dither_buffer.size().as_f32(), light_pos)
                    .as_r32();

                let mut scale: f32 = 1.0;
                // NOTE: hardcoded relation to some widgets to hide when they're open
                let hide_under = [
                    Some(&self.ui.options.options.state),
                    Some(&self.ui.practice.state),
                    self.ui
                        .options
                        .options
                        .palette
                        .edit_palette
                        .as_ref()
                        .map(|w| &w.state),
                    Some(&self.ui.detailed_score.state),
                ];
                for hide_under in hide_under {
                    if let Some(hide_under) = hide_under
                        && hide_under.visible
                    {
                        /// pixel margin to determine when the light should start hiding
                        /// as a neat little bug-turned-feature mhm
                        const MARGIN: f32 = 200.0;
                        if let Some(collision) = Collider::circle(
                            vec2(light.pos_x, light.light_y.current).as_r32(),
                            r32(MARGIN),
                        )
                        .collide(&Collider::aabb(hide_under.position.as_r32()))
                        {
                            scale = scale.min(
                                (1.0 - collision.penetration.as_f32() / MARGIN).clamp(0.0, 1.0),
                            );
                        }
                    }
                }

                let radius = (self
                    .camera
                    .screen_to_world(self.framebuffer_size.as_f32(), vec2(0.0, 0.0))
                    - self
                        .camera
                        .screen_to_world(self.framebuffer_size.as_f32(), vec2(light.radius, 0.0)))
                .len()
                .as_r32()
                    * r32(scale);

                self.util.draw_light_gradient(
                    &Collider::new(light_pos, Shape::Circle { radius }),
                    r32(-1.0),
                    crate::render::THEME.light,
                    &self.camera,
                    &mut dither_buffer,
                );
            };

            draw_light(&self.ui.level_select.light_level);
            if self.ui.level_select.tab_diffs.state.visible {
                draw_light(&self.ui.level_select.light_diff);
            }
        }

        self.util
            .draw_player(&self.state.player, &self.camera, &mut dither_buffer);
        if let Some(button) = &self.transition_button {
            self.util
                .draw_button(button, "", &THEME, &self.camera, &mut dither_buffer);
        }
        if fading || self.transition_button.is_some() {
            self.util.draw_text(
                "made in rust btw",
                vec2(0.0, -3.0).as_r32(),
                TextRenderOptions::new(0.5).color(THEME.dark),
                &self.camera,
                &mut dither_buffer,
            );
        }
        self.dither
            .finish(self.state.real_time, &theme.transparent());
        geng_utils::texture::DrawTexture::new(self.dither.get_buffer())
            .fit_screen(vec2(0.5, 0.5), buffer)
            .draw(&geng::PixelPerfectCamera, &self.context.geng, buffer);

        self.post.post_process(
            &options,
            crate::render::post::PostVfx::minimal(
                self.state.real_time,
                options.graphics.crt.enabled,
                options.graphics.colors,
            ),
            framebuffer,
        );

        self.ui_context.frame_end();
    }

    fn handle_event(&mut self, event: geng::Event) {
        if self.ui_context.handle_event(&event) {
            return;
        }
        match event {
            geng::Event::KeyPress {
                key: geng::Key::F11,
            } => self.context.geng.window().toggle_fullscreen(),
            geng::Event::KeyPress {
                key: geng::Key::Escape,
            } => {
                if self.state.confirm_popup.take().is_some() {
                    if let Some(confirm) = &mut self.ui.confirm {
                        confirm.window.request = Some(WidgetRequest::Close);
                    }
                    return;
                }
                #[cfg(feature = "online")]
                if let Some(sync) = &mut self.ui.sync {
                    sync.window.request = Some(WidgetRequest::Close);
                    return;
                }
                if self
                    .ui
                    .options
                    .options
                    .palette
                    .edit_palette
                    .take()
                    .is_some()
                {
                } else if self.ui.practice.window.show.time.is_above_min() {
                    self.ui.practice.window.request = Some(WidgetRequest::Close);
                } else if self.ui.explore.window.show.time.is_above_min() {
                    self.ui.explore.window.request = Some(WidgetRequest::Close);
                } else if self.ui.leaderboard.window.show.time.is_above_min() {
                    self.ui.leaderboard.window.request = Some(WidgetRequest::Close);
                } else if self.state.switch_diff.take().is_some()
                    || self.state.switch_level.take().is_some()
                {
                } else {
                    // Go to main menu
                    self.state.exit = true;
                }
            }
            geng::Event::TouchStart(touch) if self.active_touch.is_none() => {
                // self.enable_touch_mod();
                self.active_touch = Some(touch.id);
            }
            geng::Event::TouchMove(touch) if Some(touch.id) == self.active_touch => {
                // self.enable_touch_mod();
                self.ui_context.cursor.cursor_move(touch.position.as_f32());
            }
            geng::Event::TouchEnd(touch) if Some(touch.id) == self.active_touch => {
                self.active_touch = None;
            }
            _ => (),
        }
    }

    fn fixed_update(&mut self, delta_time: f64) {
        let delta_time = FloatTime::new(delta_time as _);
        self.state.player.update_tail(delta_time);
    }

    fn update(&mut self, delta_time: f64) {
        let delta_time = FloatTime::new(delta_time as f32);
        self.context.update(delta_time);
        self.state.real_time += delta_time;

        self.context
            .geng
            .window()
            .set_cursor_type(geng::CursorType::None);

        let options = self.context.get_options();

        self.ui_context.update(delta_time.as_f32());

        // Main music
        let main_music_volume = if self.ui.options.options.gameplay.music_offset.state.hovered {
            0.0
        } else {
            1.0
        };
        self.context
            .music
            .set_main_music_volume(main_music_volume * crate::MAIN_MUSIC_VOLUME);

        let target_music = || {
            self.state
                .selected_level
                .as_ref()
                .and_then(|group| self.state.context.local.get_group(group.data))
                .and_then(|group| group.local.music.clone())
        };
        if self.ui.explore.state.visible {
            let music_change = || {
                let current = self.context.music.current_static();
                let target = target_music();
                match (current, target) {
                    (None, None) => false,
                    (Some(a), Some(b)) => Rc::ptr_eq(&a.sound, &b.sound),
                    _ => true,
                }
            };
            let t = if !self.ui.explore.window.show.going_up && music_change() {
                self.ui.explore.window.show.time.get_ratio()
            } else {
                1.0
            };
            self.context.music.set_volume(t);
        } else {
            // Music volume
            let t = (1.0 - self.play_button.hover_time.get_ratio().as_f32())
                .min(show_ratio(&self.state.selected_level).unwrap_or(0.0))
                .min(
                    if self.ui.options.options.gameplay.music_offset.state.hovered {
                        0.0
                    } else {
                        1.0
                    },
                );
            self.context.music.fade_to_volume(t);

            // Playing music
            if let Some(active) = target_music() {
                self.context.music.switch(&active, true); // TODO: rng start
            } else {
                self.context.music.stop();
            }
        }
        self.context.music.set_speed(1.0);

        if self.state.practice_section.is_some() {
            self.play_button.force_fade = true;
        }

        if let Some(button) = &mut self.transition_button {
            button.force_fade = true;
            button.update(false, delta_time * r32(4.0));
            if button.hover_time.is_max() {
                button.force_unfade = true;
            } else if button.hover_time.is_min() {
                self.transition_button = None;
            }
        }

        self.state.options.preview.update(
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

        let game_pos = geng_utils::layout::fit_aabb(
            self.dither.get_render_size().as_f32(),
            Aabb2::ZERO.extend_positive(self.framebuffer_size.as_f32()),
            vec2(0.5, 0.5),
        );
        let pos = self.ui_context.cursor.position - game_pos.bottom_left();
        let cursor_world = self.camera.screen_to_world(game_pos.size(), pos);

        // Update player cursor size
        self.state.options.player_size.update(delta_time.as_f32());
        self.state.player.collider.shape = Shape::circle(self.state.options.player_size.current);

        // Update player cursor
        self.state.player.collider.position = cursor_world.as_r32();
        self.state.player.reset_distance();
        let hovering = if !self.ui_focused && self.state.selected_diff.is_some() {
            self.state
                .player
                .update_distance_simple(&self.play_button.base_collider);

            let hovering = self
                .play_button
                .base_collider
                .contains(cursor_world.as_r32());
            if hovering && self.ui_context.cursor.left.was_down {
                self.play_button.force_fade = true;
            }
            hovering
        } else {
            false
        };
        self.play_button.update(hovering, delta_time);
        if self.play_button.is_fading() {
            self.play_level();
        }

        self.state.leaderboard.get_mut().poll();
        if let Some(player) = self.state.leaderboard.get_loaded().player {
            self.state.player.info.id = player;
        }

        self.update_active_level(delta_time);
        self.update_active_diff(delta_time);
        self.update_leaderboard();

        self.context.local.poll();
        self.state
            .notifications
            .extend(self.context.local.take_notifications());

        let edit_level = self
            .state
            .edit_level
            .take()
            .map(|(group_index, level_index)| {
                log::debug!("Requested edit for group {group_index:?}, level {level_index:?}");
                let local = self.state.context.local.inner.borrow();
                let group = local
                    .groups
                    .get(group_index)
                    .ok_or_else(|| anyhow!("Group not found for {:?}", group_index))?;
                let music = group.local.music.clone();
                let level = level_index.and_then(|idx| {
                    let data = group.local.data.levels.get(idx)?.clone();
                    let meta = group.local.meta.levels.get(idx)?.clone();
                    Some((idx, LevelFull { meta, data }))
                });
                let group = PlayGroup {
                    group_index,
                    cached: Rc::clone(group),
                    music,
                };
                anyhow::Ok((group, level))
            });

        if let Some(edit_level) = edit_level {
            match edit_level {
                Err(err) => {
                    log::error!("Edit failed: {err:?}");
                }
                #[cfg(not(feature = "editor"))]
                Ok(_) => {
                    log::error!("Cannot edit levels in this version");
                }
                #[cfg(feature = "editor")]
                Ok((group, level)) => {
                    let level_index = level.as_ref().map(|(idx, _)| idx);
                    log::debug!(
                        "Editing group {:?}, level {:?}",
                        group.group_index,
                        level_index
                    );

                    let context = self.context.clone();
                    let manager = self.context.geng.asset_manager().clone();
                    let assets_path = run_dir().join("assets");

                    let future = async move {
                        let config: crate::editor::EditorConfig =
                            geng::asset::Load::load(&manager, &assets_path.join("editor.ron"), &())
                                .await
                                .expect("failed to load editor config");

                        if let Some((level_index, level)) = level {
                            let level = ctl_logic::PlayLevel {
                                music_offset: group.cached.local.data.music_offset,
                                group,
                                level_index,
                                level,
                                config: LevelConfig::default(),
                                editor: false,
                                start_time: Time::ZERO,
                                end_time: None,
                                transition_button: None,
                                showcase: false,
                            };
                            crate::editor::EditorState::new_level(context, config, level)
                        } else {
                            crate::editor::EditorState::new_group(context, config, group)
                        }
                    };
                    let state = geng::LoadingScreen::new(
                        &self.context.geng,
                        geng::EmptyLoadingScreen::new(&self.context.geng),
                        future,
                    );

                    self.transition = Some(geng::state::Transition::Push(Box::new(state)));
                }
            }
        }

        self.last_delta_time = delta_time;
    }
}

fn show_ratio<T>(show: &Option<ShowTime<T>>) -> Option<f32> {
    show.as_ref().map(|show| show.time.get_ratio())
}
