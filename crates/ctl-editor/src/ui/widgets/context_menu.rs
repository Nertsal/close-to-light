use super::*;

const MIN_SIZE: f32 = 20.0;

pub struct ContextMenuWidget {
    pub extension: SecondOrderState<f32>,
    pub state: WidgetState,
    pub options: Vec<OptionWidget>,
}

pub struct OptionWidget {
    pub state: WidgetState,
    pub text: TextWidget,
    pub action: EditorStateAction,
}

impl ContextMenuWidget {
    pub fn empty() -> Self {
        Self {
            extension: SecondOrderState::new(3.0, 1.0, 0.0, 0.0),
            state: WidgetState::new(),
            options: vec![],
        }
    }

    pub fn new(
        position: vec2<f32>,
        options: impl IntoIterator<Item = (impl Into<Name>, EditorStateAction)>,
    ) -> Self {
        let mut extension = SecondOrderState::new(3.0, 1.0, 0.0, 0.0);
        extension.target = 1.0;

        let mut state = WidgetState::new();
        state.position = Aabb2::point(position);

        Self {
            extension,
            state,
            options: options
                .into_iter()
                .map(|(text, action)| OptionWidget::new(text, action))
                .collect(),
        }
    }

    // pub fn open(&mut self) {
    //     self.extension.target = 1.0;
    // }

    pub fn is_open(&self) -> bool {
        self.extension.target > 0.0
    }

    pub fn close(&mut self) {
        self.extension.target = 0.0;
    }

    pub fn update(&mut self, actions: &mut Vec<EditorStateAction>, context: &UiContext) {
        self.extension.update(context.delta_time);

        let size = vec2(7.0, -1.6 * self.options.len() as f32) * context.font_size;
        let position = self.state.position.top_left();
        let position = Aabb2::from_corners(position, position + size);

        let mut state = position;
        let state = state.cut_top(self.extension.current * state.height());
        if state.width() < MIN_SIZE || state.height() < MIN_SIZE {
            return;
        }

        self.state.update(state, context);

        let position = position.extend_uniform(-context.font_size * 0.2);
        let rows = position.split_rows(self.options.len());
        for (row, widget) in rows.into_iter().zip(&mut self.options) {
            widget.update(row, actions, context);
        }

        context.update_focus(self.state.hovered);
    }
}

impl OptionWidget {
    pub fn new(text: impl Into<Name>, action: EditorStateAction) -> Self {
        Self {
            state: WidgetState::new(),
            text: TextWidget::new(text).aligned(vec2(0.0, 0.5)),
            action,
        }
    }

    pub fn update(
        &mut self,
        position: Aabb2<f32>,
        actions: &mut Vec<EditorStateAction>,
        context: &UiContext,
    ) {
        self.state.update(position, context);
        self.text
            .update(position.extend_uniform(-0.3 * context.font_size), context);
        if self.state.mouse_left.clicked {
            actions.extend([self.action.clone(), EditorStateAction::CloseContextMenu]);
        }
    }
}

impl Widget for ContextMenuWidget {
    simple_widget_state!();
    fn draw(&self, context: &UiContext, geometry: &mut Geometry) {
        let mut position = self.state.position;
        let position = position.cut_top(self.extension.current * position.height());

        if position.height() < MIN_SIZE || position.width() < MIN_SIZE {
            return;
        }

        let theme = context.theme();
        let width = context.font_size * 0.2;

        let mut window = Geometry::new();
        context
            .geometry
            .quad_outline(position, width, theme.light, &mut window);

        for option in &self.options {
            option.draw(context, &mut window);
        }

        context
            .geometry
            .quad_fill(position, width, theme.dark, &mut window);

        context.geometry.masked(position, window, geometry)
    }
}

impl Widget for OptionWidget {
    simple_widget_state!();
    fn draw(&self, context: &UiContext, geometry: &mut Geometry) {
        let width = self.text.options.size * 0.1;
        let theme = context.theme();
        let mut fg_color = theme.light;
        let mut bg_color = theme.dark;

        if self.state.hovered {
            std::mem::swap(&mut fg_color, &mut bg_color);
        }

        self.text.draw_colored(context, fg_color, geometry);

        let position = self.state.position;
        if self.state.mouse_left.pressed.is_some() {
            context.geometry.quad_fill(
                position.extend_uniform(-width * 0.5),
                width,
                bg_color,
                geometry,
            )
        } else {
            context
                .geometry
                .quad_fill(position, width, bg_color, geometry)
        };
    }
}
