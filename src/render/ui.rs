use super::{mask::MaskedRender, util::UtilRender, *};

use crate::{
    menu::{GameOptions, GameplayPreview},
    render::dither::DitherRender,
    ui::{layout::AreaOps, widget::*},
};
use ctl_render_core::{SubTexture, get_pixel_scale};

pub struct UiRender {
    context: Context,
    pub util: UtilRender,
}

impl UiRender {
    pub fn new(context: Context) -> Self {
        Self {
            util: UtilRender::new(context.clone()),
            context,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_window(
        &self,
        masked: &mut MaskedRender,
        main: Aabb2<f32>,
        head: Option<Aabb2<f32>>,
        outline_width: f32,
        theme: Theme,
        framebuffer: &mut ugli::Framebuffer,
        inner: impl FnOnce(&mut ugli::Framebuffer),
    ) {
        // let size = main.size().map(|x| x.abs().ceil() as usize);
        // let mut texture = ugli::Texture::new_with(self.geng.ugli(), size, |_| theme.dark);

        let mut mask = masked.start();

        // Check orientation of the head
        // TODO: more precise
        let head_delta = main.center() - head.as_ref().map_or(main.center(), |head| head.center());
        let head_dir = if head.is_none() {
            vec2::ZERO
        } else if head_delta.x.abs() > head_delta.y.abs() {
            vec2(1.0, 0.0)
        } else {
            vec2(0.0, 1.0)
        };

        // Fill
        if let Some(head) = head {
            self.draw_quad(head, theme.dark, framebuffer);
            mask.mask_quad(head);
        }
        mask.mask_quad(main.extend_uniform(-outline_width));
        self.draw_quad(main.extend_uniform(-outline_width), theme.dark, framebuffer);

        inner(&mut mask.color);
        masked.draw(draw_parameters(), framebuffer);

        // Outline
        if let Some(head) = head {
            let mut low = 0.0;
            let mut high = outline_width;
            if vec2::dot(head_dir, head_delta) < 0.0 {
                std::mem::swap(&mut low, &mut high);
            }
            self.draw_outline(
                head.extend_left(head_dir.x * low)
                    .extend_right(head_dir.x * high)
                    .extend_down(head_dir.y * low)
                    .extend_up(head_dir.y * high),
                outline_width,
                theme.light,
                framebuffer,
            );
        }
        self.draw_outline(main, outline_width, theme.light, framebuffer);
        if let Some(head) = head {
            let mut low = -outline_width;
            let mut high = 2.0 * outline_width;
            if vec2::dot(head_dir, head_delta) < 0.0 {
                std::mem::swap(&mut low, &mut high);
            }
            self.draw_quad(
                head.extend_uniform(-outline_width)
                    .extend_left(head_dir.x * low)
                    .extend_right(head_dir.x * high)
                    .extend_down(head_dir.y * low)
                    .extend_up(head_dir.y * high),
                theme.dark,
                framebuffer,
            );
        }
    }

    pub fn draw_texture(
        &self,
        quad: Aabb2<f32>,
        texture: &ugli::Texture,
        color: Color,
        pixel_scale: f32,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let pos = geng_utils::pixel::pixel_perfect_aabb(
            quad.center(),
            vec2(0.5, 0.5),
            (texture.size().as_f32() * pixel_scale * get_pixel_scale(framebuffer.size()))
                .map(|x| x as usize),
            &geng::PixelPerfectCamera,
            framebuffer.size().as_f32(),
        );
        self.context.geng.draw2d().textured_quad(
            framebuffer,
            &geng::PixelPerfectCamera,
            pos,
            texture,
            color,
        );
    }

    pub fn draw_subtexture(
        &self,
        quad: Aabb2<f32>,
        texture: &SubTexture,
        color: Color,
        pixel_scale: f32,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let size = texture.size().as_f32() * pixel_scale * get_pixel_scale(framebuffer.size());
        // let pos = crate::ui::layout::align_aabb(size, quad, vec2(0.5, 0.5));
        let pos = geng_utils::pixel::pixel_perfect_aabb(
            quad.center(),
            vec2(0.5, 0.5),
            size.map(|x| x.round() as usize),
            &geng::PixelPerfectCamera,
            framebuffer.size().as_f32(),
        );
        self.context.geng.draw2d().draw2d(
            framebuffer,
            &geng::PixelPerfectCamera,
            &draw2d::TexturedQuad::colored(pos, &*texture.texture, color).sub_texture(texture.uv),
        );
    }

    pub fn draw_outline(
        &self,
        quad: Aabb2<f32>,
        width: f32,
        color: Color,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let scale = get_pixel_scale(framebuffer.size());
        let (texture, real_width) = if width < 2.0 * scale {
            (&self.context.assets.sprites.border_thinner, 1.0 * scale)
        } else if width < 16.0 * scale {
            (&self.context.assets.sprites.border_thin, 2.0 * scale)
        } else {
            (&self.context.assets.sprites.border, 4.0 * scale)
        };
        self.util.draw_nine_slice(
            quad.extend_uniform(real_width - width),
            color,
            texture,
            scale,
            &geng::PixelPerfectCamera,
            framebuffer,
        );
    }

    pub fn fill_quad_width(
        &self,
        position: Aabb2<f32>,
        width: f32,
        color: Color,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let scale = get_pixel_scale(framebuffer.size());
        let (texture, real_width) = if width < 2.0 * scale {
            (&self.context.assets.sprites.fill_thinner, 1.0 * scale)
        } else if width < 16.0 * scale {
            (&self.context.assets.sprites.fill_thin, 2.0 * scale)
        } else {
            (&self.context.assets.sprites.fill, 4.0 * scale)
        };
        self.util.draw_nine_slice(
            position.extend_uniform(real_width - width),
            color,
            texture,
            scale,
            &geng::PixelPerfectCamera,
            framebuffer,
        );
    }

    pub fn draw_quad(
        &self,
        quad: Aabb2<f32>,
        color: Rgba<f32>,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        self.context.geng.draw2d().draw2d(
            framebuffer,
            &geng::PixelPerfectCamera,
            &draw2d::Quad::new(quad, color),
        );
    }

    pub fn draw_button(
        &self,
        button: &ButtonWidget,
        theme: Theme,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let state = &button.text.state;
        if !state.visible {
            return;
        }

        let width = button.text.options.size * 0.2;

        let position = state.position;
        let bg_color = theme.get_color(button.bg_color);

        if state.mouse_left.pressed.is_some() {
            self.fill_quad(position.extend_uniform(-width), bg_color, framebuffer);
        } else if state.hovered {
            self.fill_quad(position.extend_uniform(-width * 0.5), bg_color, framebuffer)
        } else {
            self.fill_quad(position, bg_color, framebuffer)
        }
        self.draw_text_colored(&button.text, theme.dark, framebuffer);
    }

    pub fn draw_icon_button(
        &self,
        icon: &IconButtonWidget,
        mut theme: Theme,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        if !icon.icon.state.visible {
            return;
        }
        if icon.icon.state.mouse_left.pressed.is_some() {
            std::mem::swap(&mut theme.light, &mut theme.highlight);
        }
        self.draw_icon(&icon.icon, theme, framebuffer);
    }

    pub fn draw_icon(&self, icon: &IconWidget, theme: Theme, framebuffer: &mut ugli::Framebuffer) {
        if !icon.state.visible {
            return;
        }

        if let Some(bg) = &icon.background {
            match bg.kind {
                IconBackgroundKind::NineSlice => {
                    let texture = //if width < 5.0 {
                        &self.context.assets.sprites.fill_thin;
                    // } else {
                    //     &self.assets.sprites.fill
                    // };
                    self.util.draw_nine_slice(
                        icon.state.position,
                        theme.get_color(bg.color),
                        texture,
                        icon.pixel_scale * get_pixel_scale(framebuffer.size()),
                        &geng::PixelPerfectCamera,
                        framebuffer,
                    );
                }
                IconBackgroundKind::Circle => {
                    self.draw_texture(
                        icon.state.position,
                        &self.context.assets.sprites.circle,
                        theme.get_color(bg.color),
                        icon.pixel_scale,
                        framebuffer,
                    );
                }
            }
        }
        self.draw_subtexture(
            icon.state.position,
            &icon.texture,
            theme.get_color(icon.color),
            icon.pixel_scale,
            framebuffer,
        );
    }

    // TODO: as text render option
    pub fn draw_text_wrapped(&self, widget: &TextWidget, framebuffer: &mut ugli::Framebuffer) {
        if !widget.state.visible {
            return;
        }

        let main = widget.state.position;
        let lines = crate::util::wrap_text(
            &self.context.assets.fonts.pixel,
            &widget.text,
            main.width() / widget.options.size,
        );
        let row = main.align_aabb(vec2(main.width(), widget.options.size), vec2(0.5, 1.0));
        let rows = row.stack(vec2(0.0, -row.height()), lines.len());

        for (line, position) in lines.into_iter().zip(rows) {
            self.util.draw_text(
                line,
                position.align_pos(widget.options.align),
                widget.options,
                &geng::PixelPerfectCamera,
                framebuffer,
            );
        }
    }

    pub fn draw_text(&self, widget: &TextWidget, framebuffer: &mut ugli::Framebuffer) {
        self.draw_text_colored(widget, widget.options.color, framebuffer)
    }

    pub fn draw_text_colored(
        &self,
        widget: &TextWidget,
        color: Color,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        if !widget.state.visible {
            return;
        }

        // Fit to area
        let mut widget = widget.clone();

        let font = &self.context.assets.fonts.pixel;
        let measure = font.measure(&widget.text, 1.0);

        let size = widget.state.position.size();
        let right = vec2(size.x, 0.0).rotate(widget.options.rotation).x;
        let left = vec2(0.0, size.y).rotate(widget.options.rotation).x;
        let width = if left.signum() != right.signum() {
            left.abs() + right.abs()
        } else {
            left.abs().max(right.abs())
        };

        let max_height = size.y * 0.9;
        let max_width = width * 0.85; // Leave some space TODO: move into a parameter or smth
        let max_size = (max_width / measure.width()).min(max_height / measure.height());
        let size = widget.options.size.min(max_size).min(max_height);

        widget.options.size = size;

        self.util.draw_text(
            &widget.text,
            geng_utils::layout::aabb_pos(widget.state.position, widget.options.align),
            widget.options.color(color),
            &geng::PixelPerfectCamera,
            framebuffer,
        );
        // self.draw_quad(
        //     widget
        //         .state
        //         .position
        //         .align_aabb(measure.size() * size, widget.options.align),
        //     Rgba::new(0.7, 0.5, 0.5, 0.75),
        //     framebuffer,
        // );
    }

    pub fn draw_slider(
        &self,
        slider: &SliderWidget,
        mut theme: Theme,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        if !slider.state.visible {
            return;
        }

        if slider.state.hovered {
            std::mem::swap(&mut theme.dark, &mut theme.light);
            self.fill_quad(slider.state.position, theme.dark, framebuffer);
        }

        self.draw_text_colored(&slider.text, theme.light, framebuffer);
        self.draw_input_widget(&slider.value, theme, framebuffer);

        if slider.bar.visible {
            self.context.geng.draw2d().quad(
                framebuffer,
                &geng::PixelPerfectCamera,
                slider.bar.position,
                theme.light,
            );
        }

        if slider.head.visible {
            let color = theme.light;
            self.context.geng.draw2d().quad(
                framebuffer,
                &geng::PixelPerfectCamera,
                slider.head.position,
                color,
            );
        }
    }

    pub fn draw_input_widget(
        &self,
        widget: &InputWidget,
        theme: Theme,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let font_size = framebuffer.size().y as f32 * 0.04;
        let color = theme.light;

        self.draw_text_colored(&widget.name, color, framebuffer);
        self.draw_text_colored(&widget.text, color, framebuffer);
        let underline_color = if widget.editing {
            Some(theme.highlight)
        } else if widget.state.hovered {
            Some(theme.light)
        } else {
            None
        };
        if let Some(color) = underline_color {
            let pos = widget.text.state.position;
            let underline = Aabb2::point(pos.center() - vec2(0.0, font_size * 0.5))
                .extend_symmetric(vec2(pos.width(), font_size * 0.1) / 2.0);
            self.context.geng.draw2d().quad(
                framebuffer,
                &geng::PixelPerfectCamera,
                underline,
                color,
            );
        }
    }

    pub fn draw_notification(
        &self,
        notification: &NotificationWidget,
        outline_width: f32,
        theme: Theme,
        masked: &mut MaskedRender,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let window = notification.state.position;
        self.draw_window(
            masked,
            window,
            None,
            outline_width,
            theme,
            framebuffer,
            |framebuffer| {
                self.draw_text_wrapped(&notification.text, framebuffer);
                self.draw_icon(&notification.confirm.icon, theme, framebuffer);
            },
        );
    }

    pub fn draw_confirm(
        &self,
        confirm: &ConfirmWidget,
        outline_width: f32,
        theme: Theme,
        masked: &mut MaskedRender,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let t = crate::util::smoothstep(confirm.window.show.time.get_ratio());

        let window = confirm.state.position;
        let min_height = outline_width * 10.0;
        let height = (t * window.height()).max(min_height);

        let window = window.with_height(height, 1.0);
        self.draw_window(
            masked,
            window,
            None,
            outline_width,
            theme,
            framebuffer,
            |framebuffer| {
                let title = confirm.title.state.position;
                self.fill_quad(title, theme.light, framebuffer);
                self.draw_text_colored(&confirm.title, theme.dark, framebuffer);
                self.draw_text(&confirm.message, framebuffer);
                self.draw_icon(&confirm.confirm_icon.icon, theme, framebuffer);
                self.draw_icon(&confirm.discard_icon.icon, theme, framebuffer);
                self.draw_button(&confirm.confirm_text, theme, framebuffer);
                self.draw_button(&confirm.discard_text, theme, framebuffer);
            },
        );
    }

    pub fn draw_score(
        &self,
        score: &ScoreWidget,
        theme: Theme,
        outline_width: f32,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let camera = &geng::PixelPerfectCamera;

        self.context.geng.draw2d().draw2d(
            framebuffer,
            camera,
            &draw2d::Quad::new(score.state.position, theme.dark),
        );

        self.draw_text(&score.music_name, framebuffer);
        self.draw_text(&score.difficulty_name, framebuffer);
        for icon in &score.modifiers {
            self.draw_icon(icon, theme, framebuffer);
        }

        self.draw_text(&score.score_text, framebuffer);
        self.draw_subtexture(
            score.grade_back.position,
            &self.context.assets.atlas.grade_back_score(),
            theme.highlight,
            score.grade.pixel_scale,
            framebuffer,
        );
        self.draw_text(&score.score_value, framebuffer);
        self.draw_text(&score.grade_text, framebuffer);
        self.draw_subtexture(
            score.grade_back.position,
            &self.context.assets.atlas.grade_back(),
            theme.light,
            score.grade.pixel_scale,
            framebuffer,
        );
        self.draw_icon(&score.grade, theme, framebuffer);
        self.draw_text(&score.completion, framebuffer);

        let mut draw_bar = |position: Aabb2<f32>,
                            light_color: Color,
                            total: usize,
                            highlight: usize,
                            light: usize,
                            danger: usize,
                            dark: usize| {
            let outline_pos = position.extend_uniform(outline_width);

            let total = total.max(1) as f32;
            let highlight = highlight as f32 / total * position.height();
            let light = light as f32 / total * position.height();
            let danger = danger as f32 / total * position.height();
            let dark = dark as f32 / total * position.height();
            self.draw_quad(position.with_height(light, 0.0), light_color, framebuffer);
            self.draw_quad(
                position.with_height(highlight, 0.0),
                theme.highlight,
                framebuffer,
            );
            self.draw_quad(
                position.extend_down(-light).extend_up(-dark),
                theme.danger,
                framebuffer,
            );
            self.draw_quad(
                position.extend_down(-light - danger),
                theme.dark,
                framebuffer,
            );
            self.draw_outline(outline_pos, outline_width, theme.light, framebuffer);
        };

        let metrics = &score.saved_score.meta.score.metrics;
        draw_bar(
            score.accuracy_bar.position,
            theme.highlight,
            metrics.discrete.total,
            0,
            metrics.discrete.perfect,
            metrics.discrete.total - metrics.discrete.perfect,
            0,
        );
        draw_bar(
            score.precision_bar.position,
            theme.light,
            metrics.dynamic.frames,
            metrics.dynamic.frames_perfect,
            metrics.dynamic.frames_light,
            metrics.dynamic.frames_red,
            metrics.dynamic.frames_black,
        );

        self.draw_text(&score.accuracy_value, framebuffer);
        self.draw_text(&score.accuracy_text, framebuffer);
        self.draw_text(&score.precision_value, framebuffer);
        self.draw_text(&score.precision_text, framebuffer);

        let outline_color = if score.id.is_some() {
            theme.highlight
        } else {
            theme.light
        };
        self.draw_outline(
            score.state.position.extend_uniform(outline_width),
            outline_width,
            outline_color,
            framebuffer,
        );
    }

    pub fn draw_leaderboard(
        &self,
        detailed_id: Option<ScoreId>,
        leaderboard: &LeaderboardWidget,
        theme: Theme,
        outline_width: f32,
        masked: &mut MaskedRender,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let camera = &geng::PixelPerfectCamera;

        self.context.geng.draw2d().draw2d(
            framebuffer,
            camera,
            &draw2d::Quad::new(leaderboard.state.position, theme.dark),
        );
        self.draw_toggle_button(&leaderboard.pin, theme, framebuffer);
        if leaderboard.reload.icon.state.visible {
            self.draw_icon(&leaderboard.reload.icon, theme, framebuffer);
        }
        self.draw_text(&leaderboard.title, framebuffer);
        self.draw_text(&leaderboard.subtitle, framebuffer);
        self.draw_text(&leaderboard.level_name, framebuffer);
        self.draw_text(&leaderboard.status, framebuffer);

        // self.draw_quad(
        //     leaderboard.separator_title.position,
        //     theme.light,
        //     framebuffer,
        // );

        let mut buffer = masked.start();

        buffer.mask_quad(leaderboard.rows_state.position);

        for row in &leaderboard.rows {
            self.draw_text(&row.rank, &mut buffer.color);
            self.draw_text(&row.player, &mut buffer.color);
            for badge in &row.badges {
                self.draw_badge(badge, theme, &mut buffer.color)
            }
            self.draw_text(&row.score, &mut buffer.color);
            self.draw_text(&row.accuracy, &mut buffer.color);
            self.draw_icon(&row.grade, theme, &mut buffer.color);

            let mut outline = row.state.position;
            if row.state.hovered {
                outline = outline.extend_uniform(-outline_width);
            }
            let outline_color = if detailed_id == Some(row.id) {
                theme.highlight
            } else {
                theme.light
            };
            self.draw_outline(outline, outline_width, outline_color, &mut buffer.color);

            for icon in &row.modifiers {
                self.draw_icon(icon, theme, &mut buffer.color);
            }
        }

        masked.draw(draw_parameters(), framebuffer);

        for tab in [&leaderboard.tab_global, &leaderboard.tab_local] {
            self.draw_toggle_button(tab, theme, framebuffer);
        }

        self.draw_quad(
            leaderboard.separator_highscore.position,
            theme.light,
            framebuffer,
        );

        if leaderboard.highscore.state.visible {
            self.draw_text(&leaderboard.highscore.rank, framebuffer);
            self.draw_text(&leaderboard.highscore.player, framebuffer);
            for badge in &leaderboard.highscore.badges {
                self.draw_badge(badge, theme, framebuffer)
            }
            self.draw_text(&leaderboard.highscore.score, framebuffer);
            self.draw_icon(&leaderboard.highscore.grade, theme, framebuffer);
            self.draw_text(&leaderboard.highscore.accuracy, framebuffer);
            for icon in &leaderboard.highscore.modifiers {
                self.draw_icon(icon, theme, framebuffer);
            }
        }
    }

    pub fn draw_badge(
        &self,
        badge: &BadgeWidget,
        theme: Theme,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        // Background
        self.fill_quad(
            badge.state.position,
            theme.get_color(badge.color),
            framebuffer,
        );

        if let Some(text) = &badge.text {
            self.draw_text_colored(text, theme.dark, framebuffer);
        }
        if let Some(icon) = &badge.icon {
            self.draw_icon(icon, theme, framebuffer);
        }
    }

    pub fn draw_toggle_widget(
        &self,
        toggle: &ToggleWidget,
        theme: Theme,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        if !toggle.state.visible {
            return;
        }

        let width = toggle.text.options.size * 0.1;

        let mut fg_color = theme.light;
        if toggle.state.hovered {
            fg_color = theme.get_color(toggle.checked_color);
        }
        if toggle.checked {
            self.fill_quad_width(
                toggle.tick.position,
                width,
                theme.get_color(toggle.checked_color),
                framebuffer,
            );
        }
        self.draw_outline(toggle.tick.position, width, fg_color, framebuffer);
        self.draw_text_colored(&toggle.text, fg_color, framebuffer);
    }

    pub fn draw_toggle_button(
        &self,
        toggle: &ToggleButtonWidget,
        theme: Theme,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let state = &toggle.state;
        if !state.visible {
            return;
        }

        // TODO: move logic to the widget
        let (bg_color, fg_color) = if toggle.selected {
            (theme.light, theme.dark)
        } else {
            (theme.dark, theme.light)
        };

        let width = toggle.text.options.size * 0.2;
        let shrink = if toggle.can_deselect && state.hovered && toggle.selected {
            width
        } else {
            0.0
        };
        let pos = state.position.extend_uniform(-shrink);
        self.draw_quad(pos.extend_uniform(-width), bg_color, framebuffer);
        if state.hovered || toggle.selected {
            self.draw_outline(pos, width, theme.light, framebuffer);
        }
        self.draw_text_colored(&toggle.text, fg_color, framebuffer);

        // NOTE: Icon's coloring is set in the widget
        if let Some(icon) = &toggle.icon {
            self.draw_icon(icon, theme, framebuffer);
        }
    }

    pub fn draw_radio_button(
        &self,
        toggle: &ToggleButtonWidget,
        theme: Theme,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let width = toggle.text.options.size * 0.2;
        let (bg_color, fg_color) = if toggle.selected {
            (theme.light, theme.dark)
        } else {
            (theme.dark, theme.light)
        };

        let outline = toggle.text.state.position;
        self.fill_quad_width(outline, width, bg_color, framebuffer);
        self.draw_text_colored(&toggle.text, fg_color, framebuffer);
        if let Some(icon) = &toggle.icon {
            self.draw_icon(icon, theme, framebuffer);
        }
        self.draw_outline(outline, width, theme.light, framebuffer);
    }

    // TODO: more general name
    pub fn draw_toggle(
        &self,
        text: &TextWidget,
        width: f32,
        theme: Theme,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        self.draw_toggle_slide(
            &text.state,
            &[text],
            width,
            text.state.hovered,
            theme,
            framebuffer,
        )
    }

    // TODO: more general name
    pub fn draw_toggle_slide(
        &self,
        state: &WidgetState,
        texts: &[&TextWidget],
        width: f32,
        selected: bool,
        theme: Theme,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        if !state.visible {
            return;
        }

        let (bg_color, fg_color) = if selected {
            (theme.light, theme.dark)
        } else {
            (theme.dark, theme.light)
        };

        self.draw_quad(state.position.extend_uniform(-width), bg_color, framebuffer);

        for text in texts {
            self.draw_text_colored(text, fg_color, framebuffer);
        }

        self.draw_outline(state.position, width, theme.light, framebuffer);
    }

    pub fn fill_quad(
        &self,
        position: Aabb2<f32>,
        color: Color,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let size = position.size();
        let size = size.x.min(size.y);

        let scale = ui::get_pixel_scale(framebuffer.size());

        let texture = if size < 48.0 * scale {
            &self.context.assets.sprites.fill_thin
        } else {
            &self.context.assets.sprites.fill
        };
        self.util.draw_nine_slice(
            position,
            color,
            texture,
            scale,
            &geng::PixelPerfectCamera,
            framebuffer,
        );
    }

    pub fn draw_profile(
        &self,
        ui: &ProfileWidget,
        theme: Theme,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        self.draw_text_colored(&ui.offline, theme.light, framebuffer);

        let register = &ui.register;
        if register.state.visible {
            // self.draw_input(&register.username, framebuffer);
            // self.draw_input(&register.password, framebuffer);
            // self.draw_button(&register.login, framebuffer);
            // self.draw_button(&register.register, framebuffer);
            self.draw_text_colored(&register.login_with, theme.light, framebuffer);
            self.draw_icon(&register.discord.icon, theme, framebuffer);
            #[cfg(feature = "steam")]
            self.draw_icon(&register.steam.icon, theme, framebuffer);
        }

        let logged = &ui.logged;
        if logged.state.visible {
            self.draw_text_colored(&logged.username, theme.light, framebuffer);
            self.draw_button(&logged.logout, theme, framebuffer);
        }

        let connecting = &ui.connecting;
        if connecting.state.visible {
            self.draw_text_colored(connecting, theme.light, framebuffer);
        }
    }

    pub fn draw_options(
        &mut self,
        masked: &mut MaskedRender,
        dither: &mut DitherRender,
        ui: &OptionsButtonWidget,
        state: &GameOptions,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let options = state.context.get_options();
        let theme = options.theme;

        let width = 12.0;
        let options_pos = ui
            .options
            .state
            .position
            .extend_positive(vec2::splat(width));

        self.draw_window(
            masked,
            options_pos,
            None,
            width,
            theme,
            framebuffer,
            |framebuffer| {
                self.draw_profile(&ui.options.profile, theme, framebuffer);

                self.draw_quad(ui.options.separator.position, theme.light, framebuffer);

                {
                    // Volume
                    let volume = &ui.options.volume;
                    self.draw_text(&volume.title, framebuffer);
                    self.draw_slider(&volume.master, theme, framebuffer);
                    self.draw_toggle_widget(&volume.main_menu_enabled, theme, framebuffer);
                }

                {
                    // Palette
                    let palette = &ui.options.palette;
                    self.draw_text(&palette.title, framebuffer);
                    for palette in
                        itertools::chain![&palette.palettes_builtin, &palette.palettes_custom]
                    {
                        self.draw_palette_widget(palette, theme, framebuffer);
                    }
                    self.draw_button(&palette.create_palette, theme, framebuffer);
                }

                {
                    // Gameplay
                    let gameplay = &ui.options.gameplay;
                    self.draw_text(&gameplay.title, framebuffer);
                    self.draw_slider(&gameplay.music_offset, theme, framebuffer);
                }

                {
                    // Graphics
                    let graphics = &ui.options.graphics;
                    self.draw_text(&graphics.title, framebuffer);
                    self.draw_toggle_widget(&graphics.fullscreen, theme, framebuffer);
                    self.draw_toggle_widget(&graphics.vsync, theme, framebuffer);

                    if graphics.crt.state.visible {
                        self.draw_icon_button(&graphics.crt.reset, theme, framebuffer);
                        self.draw_toggle_widget(&graphics.crt.inner, theme, framebuffer);
                    }
                    if graphics.brightness.state.visible {
                        self.draw_icon_button(&graphics.brightness.reset, theme, framebuffer);
                        self.draw_slider(&graphics.brightness.inner, theme, framebuffer);
                    }
                    if graphics.blue.state.visible {
                        self.draw_icon_button(&graphics.blue.reset, theme, framebuffer);
                        self.draw_slider(&graphics.blue.inner, theme, framebuffer);
                    }
                    if graphics.saturation.state.visible {
                        self.draw_icon_button(&graphics.saturation.reset, theme, framebuffer);
                        self.draw_slider(&graphics.saturation.inner, theme, framebuffer);
                    }
                    if graphics.telegraph_color.state.visible {
                        self.draw_icon_button(&graphics.telegraph_color.reset, theme, framebuffer);
                        self.draw_color_select(&graphics.telegraph_color.inner, theme, framebuffer);
                    }
                    if graphics.telegraph_brightness.state.visible {
                        self.draw_icon_button(
                            &graphics.telegraph_brightness.reset,
                            theme,
                            framebuffer,
                        );
                        self.draw_slider(&graphics.telegraph_brightness.inner, theme, framebuffer);
                    }
                    if graphics.telegraph_width.state.visible {
                        self.draw_icon_button(&graphics.telegraph_width.reset, theme, framebuffer);
                        self.draw_slider(&graphics.telegraph_width.inner, theme, framebuffer);
                    }
                    if graphics.perfect_color.state.visible {
                        self.draw_icon_button(&graphics.perfect_color.reset, theme, framebuffer);
                        self.draw_color_select(&graphics.perfect_color.inner, theme, framebuffer);
                    }
                }

                {
                    // Cursor
                    let cursor = &ui.options.cursor;
                    self.draw_text(&cursor.title, framebuffer);
                    if cursor.show_trail.state.visible {
                        self.draw_icon_button(&cursor.show_trail.reset, theme, framebuffer);
                        self.draw_toggle_widget(&cursor.show_trail.inner, theme, framebuffer);
                    }
                    if cursor.inner_radius.state.visible {
                        self.draw_icon_button(&cursor.inner_radius.reset, theme, framebuffer);
                        self.draw_slider(&cursor.inner_radius.inner, theme, framebuffer);
                    }
                    if cursor.show_perfect_radius.state.visible {
                        self.draw_icon_button(
                            &cursor.show_perfect_radius.reset,
                            theme,
                            framebuffer,
                        );
                        self.draw_toggle_widget(
                            &cursor.show_perfect_radius.inner,
                            theme,
                            framebuffer,
                        );
                    }
                    if cursor.outer_radius.state.visible {
                        self.draw_icon_button(&cursor.outer_radius.reset, theme, framebuffer);
                        self.draw_slider(&cursor.outer_radius.inner, theme, framebuffer);
                    }
                    if cursor.outer_color.state.visible {
                        self.draw_icon_button(&cursor.outer_color.reset, theme, framebuffer);
                        self.draw_color_select(&cursor.outer_color.inner, theme, framebuffer);
                    }
                    if cursor.show_rhythm_circles.state.visible {
                        self.draw_icon_button(
                            &cursor.show_rhythm_circles.reset,
                            theme,
                            framebuffer,
                        );
                        self.draw_toggle_widget(
                            &cursor.show_rhythm_circles.inner,
                            theme,
                            framebuffer,
                        );
                    }
                    if cursor.show_rhythm_only_miss.state.visible {
                        self.draw_icon_button(
                            &cursor.show_rhythm_only_miss.reset,
                            theme,
                            framebuffer,
                        );
                        self.draw_toggle_widget(
                            &cursor.show_rhythm_only_miss.inner,
                            theme,
                            framebuffer,
                        );
                    }
                }

                // Scrollbar
                self.draw_outline(ui.options.scrollbar.position, 4.0, theme.light, framebuffer);
                self.fill_quad_width(
                    ui.options.scrollbar_handle.position,
                    4.0,
                    theme.light,
                    framebuffer,
                );
            },
        );

        // Edit palette
        if let Some(edit) = &ui.options.palette.edit_palette {
            self.draw_palette_edit(masked, edit, theme, framebuffer);
        }

        // Preview effect
        let preview = if ui.options.graphics.telegraph_color.state.hovered {
            Some(ui.options.graphics.telegraph_color.state.position)
        } else if ui.options.graphics.telegraph_brightness.state.hovered {
            Some(ui.options.graphics.telegraph_brightness.state.position)
        } else if ui.options.graphics.telegraph_width.state.hovered {
            Some(ui.options.graphics.telegraph_width.state.position)
        } else if ui.options.graphics.perfect_color.state.hovered {
            Some(ui.options.graphics.perfect_color.state.position)
        } else {
            None
        };
        if let Some(hovered) = preview {
            self.draw_preview(
                masked,
                dither,
                &state.preview,
                &options,
                hovered,
                framebuffer,
            );
        } else if ui.options.gameplay.music_offset.state.hovered {
            self.draw_music_offset_calibration(
                masked,
                options,
                state.preview.real_time,
                ui.options.gameplay.music_offset.state.position,
                framebuffer,
            );
        }
    }

    fn draw_palette_edit(
        &self,
        masked: &mut MaskedRender,
        edit: &PaletteEditWidget,
        global_theme: Theme,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let font_size = framebuffer.size().y as f32 * 0.04;
        self.draw_window(
            masked,
            edit.state.position,
            None,
            font_size * 0.2,
            global_theme,
            framebuffer,
            |framebuffer| {
                self.draw_icon_button(&edit.paste, global_theme, framebuffer);
                self.draw_icon_button(&edit.copy, global_theme, framebuffer);
                self.draw_icon_button(&edit.confirm, global_theme, framebuffer);
                self.draw_input_widget(&edit.name, global_theme, framebuffer);

                // palette
                for (widget, color) in &edit.palette_colors {
                    let outline_color = if *color == edit.selected_color {
                        edit.palette.highlight
                    } else if widget.hovered {
                        edit.palette.dark
                    } else {
                        edit.palette.light
                    };
                    let color = edit.palette.get_color(*color);
                    self.fill_quad_width(widget.position, font_size * 0.1, color, framebuffer);
                    self.draw_outline(widget.position, font_size * 0.1, outline_color, framebuffer);
                }

                self.draw_icon_button(&edit.paste_hex, global_theme, framebuffer);
                self.draw_input_widget(&edit.edit_hex, global_theme, framebuffer);
                self.draw_slider(&edit.edit_slider1, global_theme, framebuffer);
                self.draw_slider(&edit.edit_slider2, global_theme, framebuffer);
                self.draw_slider(&edit.edit_slider3, global_theme, framebuffer);

                // color quad
                // TODO: depends on color mode
                let shader = &self.context.assets.shaders.color_quad_hsl;
                let hue = edit.edit_color.as_hsla().h;
                let quad = edit.color_quad.position.extend_uniform(font_size * 0.1);
                let transform = mat3::translate(quad.center()) * mat3::scale(quad.size() / 2.0);
                ugli::draw(
                    framebuffer,
                    shader,
                    ugli::DrawMode::TriangleFan,
                    &self.util.unit_quad,
                    (
                        ugli::uniforms! {
                            u_model_matrix: transform,
                            u_hue: hue,
                        },
                        &geng::PixelPerfectCamera.uniforms(framebuffer.size().as_f32()),
                    ),
                    draw_parameters(),
                );

                // color quad border
                self.draw_outline(
                    edit.color_quad.position.extend_uniform(font_size * 0.2),
                    font_size * 0.1,
                    global_theme.light,
                    framebuffer,
                );

                // color quad point
                let point = Aabb2::point(edit.color_quad_point).extend_uniform(font_size * 0.2);
                self.draw_quad(
                    point.extend_uniform(-font_size * 0.1),
                    global_theme.dark,
                    framebuffer,
                );
                self.draw_outline(point, font_size * 0.1, global_theme.highlight, framebuffer);
            },
        );

        // tooltip
        if edit.tooltip.state.visible {
            self.fill_quad_width(
                edit.tooltip.state.position,
                font_size * 0.1,
                global_theme.dark,
                framebuffer,
            );
            self.draw_text(&edit.tooltip, framebuffer);
            self.draw_outline(
                edit.tooltip.state.position,
                font_size * 0.1,
                global_theme.light,
                framebuffer,
            );
        }
    }

    fn draw_palette_widget(
        &self,
        palette: &PaletteWidget,
        global_theme: Theme,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let font_size = framebuffer.size().y as f32 * 0.04;

        let mut theme = global_theme;
        if palette.state.hovered || palette.palette == theme {
            std::mem::swap(&mut theme.dark, &mut theme.light);
            self.fill_quad(palette.state.position, theme.dark, framebuffer);
        }

        self.draw_text_colored(&palette.name, theme.light, framebuffer);

        let mut quad = |i: f32, color: Color| {
            let pos = palette.visual.position;
            let pos = Aabb2::point(pos.bottom_left()).extend_positive(vec2::splat(pos.height()));
            let pos = pos.translate(vec2(i * pos.width(), 0.0));
            self.context.geng.draw2d().draw2d(
                framebuffer,
                &geng::PixelPerfectCamera,
                &draw2d::Quad::new(pos, color),
            );
        };
        quad(0.0, palette.palette.dark);
        quad(1.0, palette.palette.light);
        quad(2.0, palette.palette.danger);
        quad(3.0, palette.palette.highlight);

        let outline_width = font_size * 0.1;
        self.draw_outline(
            palette.visual.position.extend_uniform(outline_width),
            outline_width,
            theme.light,
            framebuffer,
        );

        self.draw_icon_button(&palette.edit, global_theme, framebuffer);
        self.draw_icon_button(&palette.delete, global_theme, framebuffer);
    }

    fn draw_color_select(
        &self,
        widget: &ColorSelectWidget,
        theme: Theme,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        if !widget.state.visible {
            return;
        }

        let font_size = framebuffer.size().y as f32 * 0.04;
        let outline_width = font_size * 0.1;

        self.draw_text(&widget.title, framebuffer);
        for (w, color) in &widget.colors {
            let pos = w.position;
            let fill_color = theme.get_color(*color);
            self.fill_quad_width(pos, outline_width, fill_color, framebuffer);
            if w.hovered || widget.selected_color == *color {
                let mut outline_color = theme.light;
                if outline_color == fill_color {
                    outline_color = theme.highlight;
                };
                self.draw_outline(pos, outline_width, outline_color, framebuffer);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_level(
        &self,
        dither: &mut DitherRender,
        level_state: &LevelState,
        player: Option<&Player>,
        camera: &Camera2d,
        options: &Options,
        real_time: FloatTime,
    ) {
        let theme = options.theme;

        let mut framebuffer = dither.start();

        // Lights
        for light in &level_state.lights {
            let color = if light.danger {
                THEME.danger
            } else {
                THEME.light
            };
            self.util.draw_light_gradient(
                &light.collider,
                light.hollow,
                color,
                camera,
                &mut framebuffer,
            );
        }

        if let Some(player) = player {
            self.util
                .draw_player_with(options, player, camera, &mut framebuffer);
        }

        let mut framebuffer = dither.finish(real_time, &theme);

        // Telegraphs
        for tele in &level_state.telegraphs {
            let mut color = if tele.light.danger {
                theme.danger
            } else {
                theme.get_color(options.graphics.lights.telegraph_color)
            };
            color = color.map_rgb(|x| x * options.graphics.lights.telegraph_brightness);
            self.util.draw_telegraph(
                &tele.light.collider,
                options.graphics.lights.telegraph_width,
                color,
                camera,
                &mut framebuffer,
            );
        }
    }

    fn draw_preview(
        &mut self,
        masked: &mut MaskedRender,
        dither: &mut DitherRender,
        preview: &GameplayPreview,
        options: &Options,
        setting: Aabb2<f32>,
        old_framebuffer: &mut ugli::Framebuffer,
    ) {
        let font_size = old_framebuffer.size().y as f32 * 0.04;

        // Render the level
        self.draw_level(
            dither,
            &preview.state,
            Some(&preview.player),
            &preview.camera,
            options,
            preview.real_time,
        );

        // Draw the window
        let popup_size = vec2(PREVIEW_RESOLUTION.as_f32().aspect(), 1.0) * 6.0 * font_size;
        let mut popup = Aabb2::point(setting.top_left() + vec2(-2.0, 1.5) * font_size)
            .extend_positive(popup_size);
        if popup.max.y > old_framebuffer.size().y as f32 {
            popup = popup.translate(vec2(0.0, -popup.height() - 3.0 * font_size));
        }
        let width = 12.0;
        self.draw_window(
            masked,
            popup,
            None,
            width,
            options.theme,
            old_framebuffer,
            |framebuffer| {
                geng_utils::texture::DrawTexture::new(dither.get_buffer())
                    .fit(popup, vec2(0.5, 0.5))
                    .draw(&geng::PixelPerfectCamera, &self.context.geng, framebuffer);
            },
        );
    }

    fn draw_music_offset_calibration(
        &self,
        masked: &mut MaskedRender,
        options: Options,
        time: FloatTime,
        setting: Aabb2<f32>,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let font_size = framebuffer.size().y as f32 * 0.04;

        let popup_size = vec2(7.0, 4.5) * font_size;
        let mut popup = Aabb2::point(setting.top_left() + vec2(-2.0, 1.5) * font_size)
            .extend_positive(popup_size);
        if popup.max.y > framebuffer.size().y as f32 {
            popup = popup.translate(vec2(0.0, -popup.height() - 3.0 * font_size));
        }
        let overflow_x = popup.max.x - framebuffer.size().x as f32 + 3.0 * font_size;
        if overflow_x > 0.0 {
            popup = popup.translate(vec2(-overflow_x, 0.0));
        }

        let width = 12.0;
        self.draw_window(
            masked,
            popup,
            None,
            width,
            options.theme,
            framebuffer,
            |framebuffer| {
                // TODO
                let camera = &geng::PixelPerfectCamera;
                let theme = options.theme;

                let mut popup = popup.extend_uniform(-width);
                let timeline = popup.cut_bottom(font_size * 2.0);

                // Text
                let mut text = TextWidget::new("Adjust offset until audio matches visual")
                    .aligned(vec2(0.0, 1.0));
                text.options.color = theme.light;
                text.options.size = font_size;
                text.state.position = popup.extend_uniform(-width);
                self.draw_text_wrapped(&text, framebuffer);

                // Timeline
                self.context.geng.draw2d().quad(
                    framebuffer,
                    camera,
                    timeline.with_height(font_size * 0.1, 0.5),
                    theme.light,
                );

                // Tick
                let t = (time.as_f32().fract() - 0.5).abs() * 2.0;
                let tick = timeline.align_aabb(vec2(0.2, 0.75) * timeline.height(), vec2(t, 0.5));
                self.draw_subtexture(
                    tick,
                    &self.context.assets.atlas.timeline_tick_big(),
                    theme.highlight,
                    1.0,
                    framebuffer,
                );
            },
        );
    }

    /// For levels and diffs select.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_item_widget(
        &self,
        state: &WidgetState,
        iconless_state: &WidgetState,
        text: &crate::ui::widget::TextWidget,
        selected: bool,
        width: f32,
        theme: Theme,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let (bg_color, fg_color, out_color) = if selected {
            (theme.light, theme.dark, theme.light)
        } else if state.hovered {
            (theme.light, theme.dark, theme.dark)
        } else {
            (theme.dark, theme.light, theme.light)
        };
        let outline_width = width;
        self.fill_quad_width(
            iconless_state.position,
            outline_width,
            bg_color,
            framebuffer,
        );
        self.draw_text_colored(text, fg_color, framebuffer);
        self.draw_outline(
            iconless_state.position,
            outline_width,
            out_color,
            framebuffer,
        );
    }
}
