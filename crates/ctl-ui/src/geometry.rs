use ctl_assets::Assets;
use ctl_core::{prelude::Color, types::Name};
use ctl_render_core::{SubTexture, TextRenderOptions};
use geng::prelude::*;
use geng_utils::conversions::Vec2RealConversions;
use smallvec::SmallVec;

use super::layout::AreaOps;

#[derive(Clone)]
pub struct GeometryContext {
    assets: Rc<Assets>,
    pub framebuffer_size: vec2<usize>,
    pub pixel_scale: f32,
    z_index_override: Rc<RefCell<ZIndexOverride>>,
}

struct ZIndexOverride {
    z_index: f32,
    stack: SmallVec<[f32; 16]>,
}

impl ZIndexOverride {
    pub fn new() -> Self {
        Self {
            z_index: 0.0,
            stack: SmallVec::new(),
        }
    }

    pub fn push(&mut self, z_index: i64) {
        let z_index = -z_index as f32 * 1e-4;
        self.stack.push(z_index);
        self.z_index += z_index;
    }

    pub fn pop(&mut self) {
        if let Some(z_index) = self.stack.pop() {
            self.z_index -= z_index;
        }
    }

    pub fn clear(&mut self) {
        self.stack.clear();
        self.z_index = 0.0;
    }
}

pub struct ZIndexOverideRef {
    handle: Rc<RefCell<ZIndexOverride>>,
}

impl Drop for ZIndexOverideRef {
    fn drop(&mut self) {
        self.handle.borrow_mut().pop()
    }
}

#[derive(Default, Debug)]
pub struct Geometry {
    // TODO: bake text into triangles
    pub triangles: Vec<GeometryTriangleVertex>,
    pub text: Vec<GeometryText>,
    pub masked: Vec<MaskedGeometry>,
}

#[derive(Debug)]
pub struct MaskedGeometry {
    pub z_index: f32,
    pub clip_rect: Aabb2<f32>,
    pub geometry: Geometry,
}

#[derive(ugli::Vertex, Debug, Clone, Copy, PartialEq)]
pub struct GeometryTriangleVertex {
    // /// Vertex z-index
    pub a_z: f32,
    /// Vertex position
    pub a_pos: vec2<f32>,
    /// Vertex color
    pub a_color: Color,
    /// Texture coordinates (when using a texture)
    pub a_vt: vec2<f32>,
}

#[derive(Debug)]
pub struct GeometryText {
    pub z_index: f32,
    pub text: Name,
    pub position: vec2<f32>,
    pub options: TextRenderOptions,
}

impl Geometry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn merge(&mut self, other: Self) {
        self.triangles.extend(other.triangles);
        self.text.extend(other.text);
        self.masked.extend(other.masked);
    }

    pub fn change_z_index(&mut self, delta: i64) {
        let delta = -(delta as f32) * 1e-5;
        for masked in &mut self.masked {
            masked.z_index += delta;
        }
        for v in &mut self.triangles {
            v.a_z += delta;
        }
        for text in &mut self.text {
            text.z_index += delta;
        }
    }

    pub fn with_z_index(mut self, z_index: i64) -> Self {
        let z_index = -z_index as f32 * 1e-4;
        for masked in &mut self.masked {
            masked.z_index += z_index;
        }
        for v in &mut self.triangles {
            v.a_z += z_index;
        }
        for text in &mut self.text {
            text.z_index += z_index;
        }
        self
    }
}

impl GeometryContext {
    pub fn new(assets: Rc<Assets>) -> Self {
        Self {
            assets,
            framebuffer_size: vec2(1, 1),
            pixel_scale: 1.0,
            z_index_override: Rc::new(RefCell::new(ZIndexOverride::new())),
        }
    }

    pub fn update(&mut self, framebuffer_size: vec2<usize>) {
        self.framebuffer_size = framebuffer_size;
        self.pixel_scale = ctl_render_core::get_pixel_scale(self.framebuffer_size);
    }

    /// Overrides the z index assigned to newly created geometry.
    /// The returned handle will automatically recover the prior z index when it is dropped.
    #[must_use]
    pub fn override_z_index(&self, z_index: i64) -> ZIndexOverideRef {
        self.z_index_override.borrow_mut().push(z_index);
        ZIndexOverideRef {
            handle: self.z_index_override.clone(),
        }
    }

    pub fn clear_z_override(&self) {
        self.z_index_override.borrow_mut().clear();
    }

    fn next_z_index(&self) -> f32 {
        self.z_index_override.borrow().z_index
    }

    pub fn masked(&self, clip_rect: Aabb2<f32>, masked: Geometry, geometry: &mut Geometry) {
        geometry.masked.push(MaskedGeometry {
            z_index: self.next_z_index(),
            clip_rect,
            geometry: masked,
        })
    }

    pub fn text(
        &self,
        text: Arc<str>,
        position: vec2<f32>,
        options: TextRenderOptions,
        geometry: &mut Geometry,
    ) {
        geometry.text.push(GeometryText {
            z_index: self.next_z_index(),
            text,
            position,
            options,
        });
    }

    pub fn nine_slice(
        &self,
        pos: Aabb2<f32>,
        color: Color,
        texture: &SubTexture,
        geometry: &mut Geometry,
    ) {
        let z_index = self.next_z_index();
        let texture_quad = texture.uv;
        let whole = Aabb2::ZERO.extend_positive(vec2::splat(1.0));

        // TODO: configurable
        let mid = Aabb2 {
            min: vec2(0.3, 0.3),
            max: vec2(0.7, 0.7),
        };

        let size =
            mid.min * texture_quad.size() * texture.texture.size().as_f32() * self.pixel_scale;
        let size = vec2(size.x.min(pos.width()), size.y.min(pos.height()));

        let tl = Aabb2::from_corners(mid.top_left(), whole.top_left());
        let tm = Aabb2::from_corners(mid.top_left(), vec2(mid.max.x, whole.max.y));
        let tr = Aabb2::from_corners(mid.top_right(), whole.top_right());
        let rm = Aabb2::from_corners(mid.top_right(), vec2(whole.max.x, mid.min.y));
        let br = Aabb2::from_corners(mid.bottom_right(), whole.bottom_right());
        let bm = Aabb2::from_corners(mid.bottom_right(), vec2(mid.min.x, whole.min.y));
        let bl = Aabb2::from_corners(mid.bottom_left(), whole.bottom_left());
        let lm = Aabb2::from_corners(mid.bottom_left(), vec2(whole.min.x, mid.max.y));

        geometry
            .triangles
            .extend(
                [tl, tm, tr, rm, br, bm, bl, lm, mid]
                    .into_iter()
                    .flat_map(|slice| {
                        let [a, b, c, d] = slice.corners().map(|a_vt| {
                            let a_pos = vec2(
                                if a_vt.x == mid.min.x {
                                    pos.min.x + size.x
                                } else if a_vt.x == mid.max.x {
                                    pos.max.x - size.x
                                } else {
                                    pos.min.x + pos.width() * a_vt.x
                                },
                                if a_vt.y == mid.min.y {
                                    pos.min.y + size.y
                                } else if a_vt.y == mid.max.y {
                                    pos.max.y - size.y
                                } else {
                                    pos.min.y + pos.height() * a_vt.y
                                },
                            );
                            GeometryTriangleVertex {
                                a_z: z_index,
                                a_pos,
                                a_color: color,
                                a_vt: texture_quad.align_pos(a_vt),
                            }
                        });
                        [a, b, c, a, c, d]
                    }),
            );
    }

    pub fn custom(&self, mut triangles: Vec<GeometryTriangleVertex>, geometry: &mut Geometry) {
        if !triangles.len().is_multiple_of(3) {
            log::error!("Custom geometry vertex count is not divisble by 3");
            return;
        }
        let z_index = self.next_z_index();
        for v in &mut triangles {
            v.a_z += z_index;
        }
        geometry.triangles.extend(triangles)
    }

    pub fn quad(&self, position: Aabb2<f32>, color: Color, geometry: &mut Geometry) {
        let z_index = self.next_z_index();

        let a_vt = self.assets.atlas.white().uv.bottom_left();
        let [a, b, c, d] = position.corners();
        geometry
            .triangles
            .extend(
                [a, b, c, a, c, d]
                    .into_iter()
                    .map(|a_pos| GeometryTriangleVertex {
                        a_z: z_index,
                        a_pos,
                        a_color: color,
                        a_vt,
                    }),
            );
    }

    pub fn quad_fill(
        &self,
        position: Aabb2<f32>,
        width: f32,
        color: Color,
        geometry: &mut Geometry,
    ) {
        let check_size = position.width().min(position.height()) / self.pixel_scale;
        let check_width = width / self.pixel_scale;
        let (texture, real_width) = if check_width < 2.0 || check_size < 24.0 {
            (&self.assets.atlas.fill_thinner(), 1.0 * self.pixel_scale)
        } else if check_width < 4.0 || check_size < 48.0 {
            (&self.assets.atlas.fill_thin(), 2.0 * self.pixel_scale)
        } else {
            (&self.assets.atlas.fill(), 4.0 * self.pixel_scale)
        };
        self.nine_slice(
            position.extend_uniform(real_width - width),
            color,
            texture,
            geometry,
        )
    }

    pub fn quad_outline(
        &self,
        position: Aabb2<f32>,
        width: f32,
        color: Color,
        geometry: &mut Geometry,
    ) {
        let check_size = position.width().min(position.height()) / self.pixel_scale;
        let check_width = width / self.pixel_scale;
        let (texture, real_width) = if check_width < 2.0 || check_size < 24.0 {
            (&self.assets.atlas.border_thinner(), 1.0 * self.pixel_scale)
        } else if check_width < 4.0 || check_size < 48.0 {
            (&self.assets.atlas.border_thin(), 2.0 * self.pixel_scale)
        } else {
            (&self.assets.atlas.border(), 4.0 * self.pixel_scale)
        };
        self.nine_slice(
            position.extend_uniform(real_width - width),
            color,
            texture,
            geometry,
        )
    }

    pub fn texture(
        &self,
        position: Aabb2<f32>,
        transform: mat3<f32>,
        color: Color,
        texture: &SubTexture,
        geometry: &mut Geometry,
    ) {
        let z_index = self.next_z_index();

        let [a, b, c, d] = position.corners();
        let a = (a, vec2(0.0, 0.0));
        let b = (b, vec2(1.0, 0.0));
        let c = (c, vec2(1.0, 1.0));
        let d = (d, vec2(0.0, 1.0));
        geometry
            .triangles
            .extend(
                [a, b, c, a, c, d]
                    .into_iter()
                    .map(|(a_pos, a_vt)| GeometryTriangleVertex {
                        a_z: z_index,
                        a_pos: (transform * a_pos.extend(1.0)).into_2d(),
                        a_color: color,
                        a_vt: texture.uv.align_pos(a_vt),
                    }),
            );
    }

    /// Pixel perfect texture
    pub fn texture_pp(
        &self,
        center: vec2<f32>,
        color: Color,
        scale: f32,
        texture: &SubTexture,
        geometry: &mut Geometry,
    ) {
        let size = (texture.uv.size() * texture.texture.size().as_f32() * self.pixel_scale * scale)
            .map(|x| x.round() as usize);
        let position = geng_utils::pixel::pixel_perfect_aabb(
            center,
            vec2(0.5, 0.5),
            size,
            &geng::PixelPerfectCamera,
            self.framebuffer_size.as_f32(),
        );

        self.texture(position, mat3::identity(), color, texture, geometry)
    }

    /// Pixel perfect texture
    pub fn texture_pp_at(
        &self,
        center: vec2<f32>,
        color: Color,
        pixels_per_unit: f32,
        texture: &SubTexture,
        geometry: &mut Geometry,
    ) {
        let size = (texture.size().as_f32() * pixels_per_unit).map(|x| x.round() as usize);
        let position = ctl_util::pixel_perfect_aabb_direct(center, vec2(0.5, 0.5), size.as_f32());

        self.texture(position, mat3::identity(), color, texture, geometry)
    }
}
