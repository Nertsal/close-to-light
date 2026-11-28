use super::*;

use crate::layout::AreaOps;

use ctl_assets::{Assets, CustomTheme, CustomThemes, Theme, ThemeColor};
use ctl_core::types::Name;

pub struct PaletteChooseWidget {
    pub state: WidgetState,
    pub title: TextWidget,
    pub palettes_builtin: Vec<PaletteWidget>,
    pub palettes_custom: Vec<PaletteWidget>,
    pub create_palette: ButtonWidget,
}

impl PaletteChooseWidget {
    pub fn new(_assets: &Assets, builtin: Vec<PaletteWidget>) -> Self {
        Self {
            state: WidgetState::new(),
            title: TextWidget::new("Palette"),
            palettes_builtin: builtin,
            palettes_custom: vec![],
            create_palette: ButtonWidget::new("+"),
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
        let mut delete_palette = None;
        for ((i, palette), pos) in
            itertools::chain![&mut self.palettes_builtin, &mut self.palettes_custom]
                .enumerate()
                .zip(rows)
        {
            let i = i.checked_sub(builtin_n);
            palette.update(pos, context, state);
            if palette.edit.icon.state.mouse_left.clicked {
                // TODO
            } else if palette.delete.icon.state.mouse_left.clicked {
                delete_palette = i;
            } else if palette.state.mouse_left.clicked {
                **state = palette.palette;
            }
        }

        if let Some(i) = delete_palette {
            themes.0.remove(i);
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
        // TODO: rename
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
