use super::*;

pub struct GeometryWidget {
    pub state: WidgetState,
    #[allow(clippy::type_complexity)]
    pub geometry: Box<dyn Fn(&WidgetState, &UiContext, &mut Geometry)>,
}

impl GeometryWidget {
    pub fn new(geometry: impl Fn(&WidgetState, &UiContext, &mut Geometry) + 'static) -> Self {
        Self {
            state: WidgetState::new(),
            geometry: Box::new(geometry),
        }
    }

    pub fn update(&mut self, position: Aabb2<f32>, context: &UiContext) {
        self.state.update(position, context);
    }
}

impl Widget for GeometryWidget {
    simple_widget_state!();
    fn draw(&self, context: &UiContext, geometry: &mut Geometry) {
        (self.geometry)(&self.state, context, geometry)
    }
}
