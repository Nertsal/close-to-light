use crate::ui::{geometry::Geometry, widget::Widget};

use super::*;

impl EditorRender {
    pub(super) fn draw_ui(&mut self, editor_ui: &EditorUi, ui: &UiContext) {
        let framebuffer = &mut ugli::Framebuffer::new(
            self.context.geng.ugli(),
            ugli::ColorAttachment::Texture(&mut self.ui_texture),
            ugli::DepthAttachment::Renderbuffer(&mut self.ui_depth),
        );
        // let theme = editor.context.get_options().theme;

        let camera = &geng::PixelPerfectCamera;
        ugli::clear(framebuffer, Some(Color::TRANSPARENT_BLACK), Some(1.0), None);

        let mut geometry = Geometry::new();
        if let Some(widget) = &editor_ui.confirm {
            widget.draw(ui, &mut geometry);
        }
        editor_ui.context_menu.draw(ui, &mut geometry);

        let geometry = RefCell::new(geometry);
        ui.geometry.clear_z_override();
        ui.state.iter_widgets(
            |w| {
                let _r = ui.geometry.override_z_index(w.state().z_index);
                w.draw_top(ui, &mut geometry.borrow_mut());
                ui.geometry.clear_z_override();
            },
            |w| {
                let _r = ui.geometry.override_z_index(w.state().z_index);
                w.draw(ui, &mut geometry.borrow_mut());
            },
        );
        let geometry = geometry.into_inner();

        self.util
            .draw_geometry(&mut self.mask_stack, geometry, camera, framebuffer);
    }
}
