use super::*;

use crate::layout::AreaOps;

use ctl_assets::{Assets, CustomTheme, CustomThemes, Theme, ThemeColor};
use ctl_context::ClipboardItem;
use ctl_core::types::Name;

pub struct PaletteChooseWidget {
    pub state: WidgetState,
    pub title: TextWidget,
    pub palettes_builtin: Vec<PaletteWidget>,
    pub palettes_custom: Vec<PaletteWidget>,
    pub create_palette: ButtonWidget,
    pub edit_palette: Option<PaletteEditWidget>,
}

impl PaletteChooseWidget {
    pub fn new(_assets: &Assets, builtin: Vec<PaletteWidget>) -> Self {
        Self {
            state: WidgetState::new(),
            title: TextWidget::new("Palette"),
            palettes_builtin: builtin,
            palettes_custom: vec![],
            create_palette: ButtonWidget::new("+"),
            edit_palette: None,
        }
    }
}

impl StatefulWidget for PaletteChooseWidget {
    type State<'a> = (&'a mut Theme, &'a mut CustomThemes);

    fn state_mut(&mut self) -> &mut WidgetState {
        &mut self.state
    }

    fn update(
        &mut self,
        position: Aabb2<f32>,
        context: &mut UiContext,
        (state, themes): &mut Self::State<'_>,
    ) {
        let mut main = position;

        // edit palette
        if let Some(edit) = &mut self.edit_palette {
            if let Some(custom) = themes.0.get_mut(edit.palette_index) {
                let size = PaletteEditWidget::desired_size(context);
                let mut pos = position
                    .align_aabb(size, vec2(0.0, 0.5))
                    .translate(vec2(-size.x - context.layout_size * 2.0, 0.0));
                let bounds = context.screen.extend_uniform(-context.font_size * 2.0);
                if pos.max.y > bounds.max.y {
                    pos = pos.translate(vec2(0.0, bounds.max.y - pos.max.y));
                }
                if pos.min.y < bounds.min.y {
                    pos = pos.translate(vec2(0.0, bounds.min.y - pos.min.y));
                }

                let mut edit_state = (&mut custom.name, &mut custom.palette);
                edit.update(pos, context, &mut edit_state);
                **state = custom.palette;

                if edit.confirm.icon.state.mouse_left.clicked {
                    self.edit_palette = None;
                }
            } else {
                log::error!("Logic error ocurred: was editing a palette but it got removed");
                self.edit_palette = None;
            }
        }

        // sync custom palettes
        ctl_util::sync_len(&mut self.palettes_custom, themes.0.len(), |_| {
            PaletteWidget::new(&context.context.assets, "", Theme::default()).custom()
        });
        for (widget, theme) in itertools::izip![&mut self.palettes_custom, &themes.0] {
            widget.name.text = theme.name.clone();
            widget.palette = theme.palette;
        }

        let title = main.cut_top(context.font_size * 1.5);
        self.title.update(title, context);

        let row = Aabb2::point(main.top_left())
            .extend_right(main.width())
            .extend_down(context.font_size * 1.2)
            .with_width(main.width() * 0.9, 0.5);
        let rows = row.stack(
            vec2(0.0, -row.height() - context.layout_size * 0.1),
            self.palettes_builtin.len() + self.palettes_custom.len() + 1,
        );
        let min_y = rows.last().unwrap().min.y;
        let create = *rows.last().unwrap();

        let builtin_n = self.palettes_builtin.len();
        let mut edit_palette = None;
        let mut delete_palette = None;
        for ((i, palette), pos) in
            itertools::chain![&mut self.palettes_builtin, &mut self.palettes_custom]
                .enumerate()
                .zip(rows)
        {
            let i = i.checked_sub(builtin_n);
            palette.update(pos, context, state);
            if palette.edit.icon.state.mouse_left.clicked {
                edit_palette = i.map(|i| (i, palette.palette));
            } else if palette.delete.icon.state.mouse_left.clicked {
                delete_palette = i;
            } else if palette.state.mouse_left.clicked {
                **state = palette.palette;
                self.edit_palette = None;
            }
        }

        if let Some((i, palette)) = edit_palette {
            self.edit_palette = Some(PaletteEditWidget::new(&context.context.assets, i, palette));
            **state = palette;
        } else if let Some(i) = delete_palette {
            themes.0.remove(i);
            self.edit_palette = None;
        }

        self.create_palette.update(
            create.align_aabb(vec2(0.5, 0.75) * create.size(), vec2(0.5, 0.5)),
            context,
        );
        if self.create_palette.text.state.mouse_left.clicked {
            // create a new palette - take the active one as base
            themes.0.push(CustomTheme {
                name: "Custom".into(),
                palette: **state,
            });
        }

        let mut position = position;
        position.min.y = min_y;
        self.state.update(position, context);
    }
}

pub struct PaletteEditWidget {
    pub state: WidgetState,
    pub tooltip: TextWidget,

    pub paste: IconButtonWidget,
    pub copy: IconButtonWidget,
    pub confirm: IconButtonWidget,

    pub name: InputWidget,
    pub palette: Theme,
    pub palette_index: usize,
    pub palette_box: WidgetState,
    pub palette_colors: Vec<(WidgetState, ThemeColor)>,

    pub selected_color: ThemeColor,
    pub edit_color: ColorEnc,
    // pub mode: ColorMode,
    pub paste_hex: IconButtonWidget,
    pub edit_hex: InputWidget,
    pub edit_slider1: SliderWidget,
    pub edit_slider2: SliderWidget,
    pub edit_slider3: SliderWidget,
    pub color_quad: WidgetState,
    pub color_quad_point: vec2<f32>,
}

#[derive(Debug, Clone, Copy)]
pub enum ColorEnc {
    Rgba(Rgba<f32>),
    Hsla(Hsla<f32>),
}

impl ColorEnc {
    pub fn as_rgba(&self) -> Rgba<f32> {
        match *self {
            ColorEnc::Rgba(rgba) => rgba,
            ColorEnc::Hsla(hsla) => hsla.into(),
        }
    }

    pub fn as_hsla(&self) -> Hsla<f32> {
        match *self {
            ColorEnc::Rgba(rgba) => rgba.into(),
            ColorEnc::Hsla(hsla) => hsla,
        }
    }
}

impl PaletteEditWidget {
    pub fn new(assets: &Assets, palette_index: usize, palette: Theme) -> Self {
        Self {
            state: WidgetState::new(),
            tooltip: TextWidget::new("<tooltip>"),

            paste: IconButtonWidget::new_normal(assets.atlas.paste()),
            copy: IconButtonWidget::new_normal(assets.atlas.copy()),
            confirm: IconButtonWidget::new_normal(assets.atlas.confirm()),

            name: InputWidget::new("Name"),
            palette,
            palette_index,
            palette_box: WidgetState::new(),
            palette_colors: vec![],

            selected_color: ThemeColor::Dark,
            edit_color: ColorEnc::Rgba(palette.dark),
            paste_hex: IconButtonWidget::new_normal(assets.atlas.paste()),
            edit_hex: InputWidget::new(""),
            edit_slider1: SliderWidget::new("Slider 1").with_precision(0),
            edit_slider2: SliderWidget::new("Slider 2").with_precision(0),
            edit_slider3: SliderWidget::new("Slider 3").with_precision(0),
            color_quad: WidgetState::new(),
            color_quad_point: vec2::ZERO,
        }
    }

    pub fn desired_size(context: &UiContext) -> vec2<f32> {
        vec2(6.0, 12.0) * context.font_size
    }
}

impl StatefulWidget for PaletteEditWidget {
    type State<'a> = (&'a mut Name, &'a mut Theme);

    fn state_mut(&mut self) -> &mut WidgetState {
        &mut self.state
    }

    fn update(
        &mut self,
        position: Aabb2<f32>,
        context: &mut UiContext,
        (state_name, theme): &mut Self::State<'_>,
    ) {
        self.palette = **theme;
        self.state.update(position, context);

        let mut tooltip = None;

        let font_size = context.font_size * 0.9;

        let icon_size = vec2(18.0, 18.0) * context.pixel_size;
        let mut icon_bar = position
            .clone()
            .cut_top(icon_size.y + 2.0 * context.pixel_size)
            .extend_symmetric(-vec2(2.0, 0.0) * context.pixel_size);
        icon_bar.cut_top(2.0 * context.pixel_size);

        // Paste icon
        let paste = icon_bar.cut_left(icon_size.x);
        self.paste.update(paste, context);
        if self.paste.icon.state.hovered {
            tooltip = Some((self.paste.icon.state.position, "paste"));
        }
        // Confirm icon
        let confirm = icon_bar.cut_right(icon_size.x);
        icon_bar.cut_right(2.0 * context.pixel_size);
        self.confirm.update(confirm, context); // confirm action has to be handled externally
        // Copy icon
        let copy = icon_bar.cut_right(icon_size.x);
        self.copy.update(copy, context);
        if self.copy.icon.state.hovered {
            tooltip = Some((self.copy.icon.state.position, "copy"));
        }

        if self.copy.icon.state.mouse_left.clicked {
            context
                .context
                .clipboard
                .set(ClipboardItem::CustomTheme(CustomTheme {
                    name: Arc::clone(state_name),
                    palette: **theme,
                }));
        }
        if self.paste.icon.state.mouse_left.clicked
            && let Some(ClipboardItem::CustomTheme(clip)) = context.context.clipboard.get()
        {
            **state_name = clip.name;
            **theme = clip.palette;
        }

        let mut main = position
            .extend_uniform(-context.pixel_size * 12.0)
            .extend_up(-context.pixel_size * 10.0);

        // Theme name
        let name = main.cut_top(font_size);
        main.cut_top(font_size * 0.25);
        if !self.name.editing {
            self.name.sync(state_name, context);
        }
        self.name.update(name, context);
        if !self.name.editing && ***state_name != self.name.raw {
            **state_name = self.name.raw.clone().into();
        }

        // Palette
        let pbox = main.cut_top(font_size);
        main.cut_top(font_size * 0.1);
        self.palette_box.update(pbox, context);
        let colors = [
            ThemeColor::Dark,
            ThemeColor::Light,
            ThemeColor::Danger,
            ThemeColor::Highlight,
        ];
        ctl_util::sync_len(&mut self.palette_colors, 4, |i| {
            (WidgetState::new(), colors[i])
        });
        let poss = pbox.split_columns(self.palette_colors.len());
        for ((widget, color), pos) in itertools::izip![&mut self.palette_colors, poss] {
            let pos = pos.square_shortside();
            widget.update(pos, context);
            if widget.hovered {
                let tip = match color {
                    ThemeColor::Dark => "dark",
                    ThemeColor::Light => "light",
                    ThemeColor::Danger => "danger",
                    ThemeColor::Highlight => "highlight",
                };
                tooltip = Some((widget.position, tip));
            }
            if widget.mouse_left.clicked {
                self.selected_color = *color;
                // reset color memory
                self.edit_color = ColorEnc::Rgba(theme.get_color(self.selected_color));
            }
        }

        // Selected color
        let orig_color = theme.get_color(self.selected_color);
        let mut color = orig_color;

        let mut hex = main.cut_top(font_size);
        // Paste hex icon
        let hex_paste = hex.cut_left(icon_size.x);
        self.paste_hex.update(hex_paste, context);
        if self.paste_hex.icon.state.hovered {
            tooltip = Some((self.paste_hex.icon.state.position, "paste"));
        }
        if self.paste_hex.icon.state.mouse_left.clicked
            && let Some(ClipboardItem::Raw(text)) = context.context.clipboard.get()
            && let Ok(parsed) = ctl_util::parse_hexcode(&text)
        {
            color = parsed;
        }
        // Color hex code
        let hex_code = color.to_string();
        if !self.edit_hex.editing {
            self.edit_hex.sync(&hex_code, context);
        }
        self.edit_hex.update(hex, context);
        if !self.edit_hex.editing
            && hex_code != self.edit_hex.raw
            && let Ok(parsed) = ctl_util::parse_hexcode(&self.edit_hex.raw)
        {
            color = parsed
        }

        // relative position of the edit_color on the color quad
        let quad_point: vec2<f32>;

        // Color components
        // TODO: select mode
        {
            let orig_hsla = if self.edit_color.as_rgba() == color {
                // use the temporary color variable to maintain hue value
                self.edit_color.as_hsla()
            } else {
                Hsla::<f32>::from(color)
            };
            let mut hsla = orig_hsla;
            if hsla.h < 0.0 {
                hsla.h += 1.0;
            }
            let components = [
                ("Hue", &mut hsla.h, 360.0),
                ("Saturation", &mut hsla.s, 100.0),
                ("Light", &mut hsla.l, 100.0),
            ];
            let sliders = [
                &mut self.edit_slider1,
                &mut self.edit_slider2,
                &mut self.edit_slider3,
            ];
            for (slider, (name, comp, scale)) in itertools::izip![sliders, components] {
                let pos = main.cut_top(font_size);
                let mut value = *comp * scale;
                slider.text.text = name.into();
                slider.update_value(pos, context, &mut value, 0.0..=scale);
                *comp = value / scale;
            }

            if self.color_quad.mouse_left.pressed.is_some() {
                let quad = self.color_quad.position;
                quad_point =
                    ((context.cursor.position - quad.min) / quad.size()).map(|x| x.clamp(0.0, 1.0));
                hsla = Hsla {
                    s: quad_point.x,
                    l: quad_point.y,
                    ..hsla
                };
            } else {
                quad_point = vec2(hsla.s, hsla.l);
            }

            if orig_hsla != hsla {
                self.edit_color = ColorEnc::Hsla(hsla);
                color = Rgba::from(hsla);
            }
        }

        if orig_color != color {
            let tc = match self.selected_color {
                ThemeColor::Dark => &mut theme.dark,
                ThemeColor::Light => &mut theme.light,
                ThemeColor::Danger => &mut theme.danger,
                ThemeColor::Highlight => &mut theme.highlight,
            };
            *tc = color;
        }

        let color = main
            .square_shortside()
            .extend_uniform(-context.pixel_size * 8.0);
        self.color_quad.update(color, context);
        self.color_quad_point = color.align_pos(quad_point);

        // tooltip
        if let Some((hovered, message)) = tooltip {
            self.tooltip.show();
            let size = vec2(1.5, 0.75) * context.font_size;
            let position = Aabb2::point(
                vec2(hovered.center().x, hovered.max.y)
                    + vec2(0.0, 0.25) * context.layout_size
                    + vec2(0.0, size.y / 2.0),
            )
            .extend_symmetric(size / 2.0);

            self.tooltip.update(position, &context.scale_font(0.5));
            self.tooltip.text = message.into();
        } else {
            self.tooltip.hide();
        }

        context.update_focus(self.state.hovered);
    }
}

pub struct PaletteWidget {
    pub state: WidgetState,
    pub visual: WidgetState,
    pub name: TextWidget,
    pub palette: Theme,
    pub edit: IconButtonWidget,
    pub delete: IconButtonWidget,
}

impl PaletteWidget {
    pub fn new(assets: &Assets, name: impl Into<Name>, palette: Theme) -> Self {
        let mut w = Self {
            state: WidgetState::new().with_sfx(WidgetSfxConfig::hover_left()),
            visual: WidgetState::new(),
            name: TextWidget::new(name),
            palette,
            edit: IconButtonWidget::new_normal(assets.atlas.edit()),
            delete: IconButtonWidget::new_danger(assets.atlas.trash()),
        };
        w.edit.hide();
        w.delete.hide();
        w
    }

    pub fn custom(mut self) -> Self {
        self.edit.show();
        self.delete.show();
        self
    }
}

impl StatefulWidget for PaletteWidget {
    type State<'a> = Theme;

    fn state_mut(&mut self) -> &mut WidgetState {
        &mut self.state
    }

    fn update(
        &mut self,
        position: Aabb2<f32>,
        context: &mut UiContext,
        state: &mut Self::State<'_>,
    ) {
        self.state.update(position, context);
        if self.state.mouse_left.clicked {
            *state = self.palette;
        }

        let main = position;

        let mut name = main;
        let visual = name.split_left(0.5);

        let height = main.height() * 0.5;
        let visual = visual.extend_left(height * 4.0 - visual.width());
        let visual = visual.extend_symmetric(vec2(0.0, height - visual.height()) / 2.0);
        self.visual.update(visual, context);

        let name = name.extend_left(-context.font_size * 0.2);
        self.name.align(vec2(0.0, 0.5));
        self.name.update(name, context);

        let icon_size = vec2(18.0, 18.0) * context.pixel_size;
        self.edit.update(
            position
                .align_aabb(icon_size, vec2(0.0, 0.5))
                .translate(vec2(-icon_size.x, 0.0)),
            context,
        );
        self.delete.update(
            position
                .align_aabb(icon_size, vec2(1.0, 0.5))
                .translate(vec2(icon_size.x, 0.0)),
            context,
        );
        // NOTE: button actions are handled by the caller
    }
}

/// Select one of the palette colors.
pub struct ColorSelectWidget {
    pub state: WidgetState,
    pub title: TextWidget,
    pub colors: Vec<(WidgetState, ThemeColor)>,
    pub selected_color: ThemeColor,
}

impl ColorSelectWidget {
    pub fn new(title: impl Into<Name>, options: impl IntoIterator<Item = ThemeColor>) -> Self {
        let colors: Vec<_> = options
            .into_iter()
            .map(|color| {
                (
                    WidgetState::new().with_sfx(WidgetSfxConfig::hover_left()),
                    color,
                )
            })
            .collect();
        Self {
            state: WidgetState::new(),
            title: TextWidget::new(title).aligned(vec2(0.0, 0.5)),
            selected_color: colors.first().map_or(ThemeColor::Light, |(_, c)| *c),
            colors,
        }
    }
}

impl StatefulWidget for ColorSelectWidget {
    type State<'a> = ThemeColor;

    fn state_mut(&mut self) -> &mut WidgetState {
        &mut self.state
    }

    fn update(
        &mut self,
        position: Aabb2<f32>,
        context: &mut UiContext,
        state: &mut Self::State<'_>,
    ) {
        let mut main = position;

        let title = main.cut_left(context.font_size * 4.0);
        self.title.update(title, context);

        let alignment = 1.0;
        let color = main.align_aabb(vec2::splat(main.height() * 0.8), vec2(alignment, 0.5));
        let colors = color.stack_aligned(
            vec2(color.width() + context.layout_size * 0.2, 0.0),
            self.colors.len(),
            vec2(alignment, 0.5),
        );
        let min_y = colors.last().unwrap().min.y;
        for ((widget, color), pos) in self.colors.iter_mut().zip(colors) {
            widget.update(pos, context);
            if widget.mouse_left.clicked {
                *state = *color;
            }
        }

        let mut position = position;
        position.min.y = min_y;
        self.state.update(position, context);
        self.selected_color = *state;
    }
}
