use mask::MaskedStack;

use super::*;

use crate::ui::geometry::Geometry;

use ctl_render_core::SubTexture;
pub use ctl_render_core::{DashRenderOptions, TextRenderOptions};
use rayon::iter::{IndexedParallelIterator, IntoParallelRefIterator, ParallelIterator};

#[derive(ugli::Vertex, Clone)]
struct FireVertex {
    i_model_matrix: mat3<f32>,
    i_color: Rgba<f32>,
    i_direction: vec2<f32>,
}

pub struct UtilRender {
    context: Context,
    pub unit_quad: ugli::VertexBuffer<draw2d::TexturedVertex>,
    fire_particles_buffer: Vec<FireVertex>,
    fire_texture: ugli::Texture,
    fire_flow_field_texture: ugli::Texture,
}

impl UtilRender {
    pub fn new(context: Context) -> Self {
        Self {
            unit_quad: geng_utils::geometry::unit_quad_geometry(context.geng.ugli()),
            fire_particles_buffer: Vec::new(),
            fire_texture: {
                let mut texture = geng_utils::texture::new_texture(
                    context.geng.ugli(),
                    dither::DITHER_RESOLUTION,
                );
                texture.set_filter(ugli::Filter::Nearest);
                texture
            },
            fire_flow_field_texture: {
                let mut texture = geng_utils::texture::new_texture(
                    context.geng.ugli(),
                    dither::DITHER_RESOLUTION,
                );
                texture.set_filter(ugli::Filter::Nearest);
                texture
            },
            context,
        }
    }

    pub fn draw_geometry(
        &self,
        masked: &mut MaskedStack,
        geometry: Geometry,
        camera: &impl geng::AbstractCamera2d,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        // log::debug!("Rendering geometry:");
        // log::debug!("^- triangles: {}", geometry.triangles.len() / 3);

        let framebuffer_size = framebuffer.size().as_f32();

        // Masked
        let mut frame = masked.pop_mask();
        for masked_geometry in geometry.masked {
            let mut masking = frame.start();
            self.draw_geometry(masked, masked_geometry.geometry, camera, &mut masking.color);
            masking.mask_quad(masked_geometry.clip_rect);
            frame.draw(
                masked_geometry.z_index,
                ugli::DrawParameters {
                    blend_mode: Some(ugli::BlendMode::straight_alpha()),
                    depth_func: Some(ugli::DepthFunc::Less),
                    ..default()
                },
                framebuffer,
            );
        }
        masked.return_mask(frame);

        // Text
        if !geometry.text.is_empty() {
            let mut text_geometry = Vec::new();
            for text in geometry.text {
                self.render_text_with(
                    text.text,
                    text.position,
                    text.z_index,
                    text.options,
                    &mut text_geometry,
                );
            }
            self.draw_text_rendered(
                text_geometry,
                ugli::DrawParameters {
                    // blend_mode: Some(ugli::BlendMode::straight_alpha()),
                    // depth_func: Some(ugli::DepthFunc::LessOrEqual),
                    depth_func: None,
                    ..default()
                },
                camera,
                framebuffer,
            );
        }

        if !geometry.triangles.is_empty() {
            // Triangles & Textures
            let triangles =
                ugli::VertexBuffer::new_dynamic(self.context.geng.ugli(), geometry.triangles);
            ugli::draw(
                framebuffer,
                &self.context.assets.shaders.texture_ui,
                ugli::DrawMode::Triangles,
                &triangles,
                (
                    ugli::uniforms! {
                        u_texture: self.context.assets.atlas.texture(),
                        u_model_matrix: mat3::identity(),
                        u_color: Color::WHITE,
                    },
                    camera.uniforms(framebuffer_size),
                ),
                ugli::DrawParameters {
                    blend_mode: Some(ugli::BlendMode::straight_alpha()),
                    depth_func: Some(ugli::DepthFunc::Less),
                    ..default()
                },
            );
        }
    }

    pub fn draw_nine_slice(
        &self,
        pos: Aabb2<f32>,
        color: Color,
        texture: &ugli::Texture,
        scale: f32,
        camera: &impl geng::AbstractCamera2d,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let whole = Aabb2::ZERO.extend_positive(vec2::splat(1.0));

        // TODO: configurable
        let mid = Aabb2 {
            min: vec2(0.3, 0.3),
            max: vec2(0.7, 0.7),
        };

        let size = mid.min * texture.size().as_f32() * scale;
        let size = vec2(size.x.min(pos.width()), size.y.min(pos.height()));

        let tl = Aabb2::from_corners(mid.top_left(), whole.top_left());
        let tm = Aabb2::from_corners(mid.top_left(), vec2(mid.max.x, whole.max.y));
        let tr = Aabb2::from_corners(mid.top_right(), whole.top_right());
        let rm = Aabb2::from_corners(mid.top_right(), vec2(whole.max.x, mid.min.y));
        let br = Aabb2::from_corners(mid.bottom_right(), whole.bottom_right());
        let bm = Aabb2::from_corners(mid.bottom_right(), vec2(mid.min.x, whole.min.y));
        let bl = Aabb2::from_corners(mid.bottom_left(), whole.bottom_left());
        let lm = Aabb2::from_corners(mid.bottom_left(), vec2(whole.min.x, mid.max.y));

        let slices: Vec<draw2d::TexturedVertex> = [tl, tm, tr, rm, br, bm, bl, lm, mid]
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
                    draw2d::TexturedVertex {
                        a_pos,
                        a_color: Color::WHITE,
                        a_vt,
                    }
                });
                [a, b, c, a, c, d]
            })
            .collect();
        let slices = ugli::VertexBuffer::new_dynamic(self.context.geng.ugli(), slices);

        ugli::draw(
            framebuffer,
            &self.context.assets.shaders.texture,
            ugli::DrawMode::Triangles,
            &slices,
            (
                ugli::uniforms! {
                    u_model_matrix: mat3::identity(),
                    u_color: color,
                    u_texture: texture,
                },
                camera.uniforms(framebuffer.size().as_f32()),
            ),
            ugli::DrawParameters {
                blend_mode: Some(ugli::BlendMode::straight_alpha()),
                ..default()
            },
        );

        // self.geng
        //     .draw2d()
        //     .textured_quad(framebuffer, camera, pos, texture, color);
    }

    pub fn draw_tiled(
        &self,
        pos: Aabb2<f32>,
        color: Color,
        texture: &SubTexture,
        scale: f32,
        camera: &impl geng::AbstractCamera2d,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let tile_size = texture.size().as_f32() * scale;

        let tiles = crate::util::tile_area_subtexture(texture.uv, tile_size, vec2::ZERO, pos);
        let tiles = ugli::VertexBuffer::new_dynamic(self.context.geng.ugli(), tiles);

        ugli::draw(
            framebuffer,
            &self.context.assets.shaders.texture,
            ugli::DrawMode::Triangles,
            &tiles,
            (
                ugli::uniforms! {
                    u_model_matrix: mat3::identity(),
                    u_color: color,
                    u_texture: &*texture.texture,
                },
                camera.uniforms(framebuffer.size().as_f32()),
            ),
            ugli::DrawParameters {
                blend_mode: Some(ugli::BlendMode::straight_alpha()),
                ..default()
            },
        );

        // self.context
        //     .geng
        //     .draw2d()
        //     .quad(framebuffer, camera, pos, color);
    }

    pub fn draw_text(
        &self,
        text: impl AsRef<str>,
        position: vec2<impl Float>,
        options: TextRenderOptions,
        camera: &impl geng::AbstractCamera2d,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        self.draw_text_with(
            text,
            position,
            0.0,
            options,
            ugli::DrawParameters {
                blend_mode: Some(ugli::BlendMode::straight_alpha()),
                ..default()
            },
            camera,
            framebuffer,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_text_with(
        &self,
        text: impl AsRef<str>,
        position: vec2<impl Float>,
        z_index: f32,
        options: TextRenderOptions,
        params: ugli::DrawParameters,
        camera: &impl geng::AbstractCamera2d,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let text = text.as_ref();
        let font = &self.context.assets.fonts.pixel;

        let position = position.map(|x| x.as_f32());
        let transform = mat3::translate(position);
        font.draw_with(
            framebuffer,
            camera,
            text, // line,
            z_index,
            options,
            transform,
            params.clone(),
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_text_with(
        &self,
        text: impl AsRef<str>,
        position: vec2<impl Float>,
        z_index: f32,
        options: TextRenderOptions,
        buffer: &mut Vec<ctl_font::GlyphInstance>,
    ) {
        let text = text.as_ref();
        let font = &self.context.assets.fonts.pixel;

        let position = position.map(|x| x.as_f32());
        let transform = mat3::translate(position);
        font.render_with(text, z_index, options, transform, buffer);
    }

    /// NOTE: the buffer must be rendered using the same font.
    pub fn draw_text_rendered(
        &self,
        buffer: Vec<ctl_font::GlyphInstance>,
        params: ugli::DrawParameters,
        camera: &impl geng::AbstractCamera2d,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let font = &self.context.assets.fonts.pixel;
        font.draw_rendered(buffer, framebuffer, camera, params);
    }

    pub fn draw_fire(
        &mut self,
        time: FloatTime,
        fire: &[FireParticle],
        camera: &impl AbstractCamera2d,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        if fire.is_empty() {
            return;
        }

        // Fire effect
        fire.par_iter()
            .map(|particle| FireVertex {
                i_model_matrix: mat3::translate(particle.position.as_f32())
                    * mat3::scale_uniform(particle.size.as_f32()),
                i_color: if particle.danger {
                    THEME.danger
                } else {
                    THEME.light
                },
                i_direction: particle.velocity.normalize_or_zero().as_f32(),
            })
            .collect_into_vec(&mut self.fire_particles_buffer);
        let fire = ugli::VertexBuffer::new_dynamic(
            self.context.geng.ugli(),
            self.fire_particles_buffer.clone(),
        );

        // Particles
        let mut fire_buffer =
            geng_utils::texture::attach_texture(&mut self.fire_texture, self.context.geng.ugli());
        ugli::clear(&mut fire_buffer, Some(Rgba::TRANSPARENT_BLACK), None, None);
        let framebuffer_size = fire_buffer.size().as_f32();
        let intensity = 0.2;
        ugli::draw(
            &mut fire_buffer,
            &self.context.assets.shaders.fire_particles,
            ugli::DrawMode::TriangleFan,
            ugli::instanced(&self.unit_quad, &fire),
            (
                ugli::uniforms! {
                    u_color: Rgba::new(intensity, intensity, intensity, 1.0),
                },
                camera.uniforms(framebuffer_size),
            ),
            ugli::DrawParameters {
                blend_mode: Some(ugli::BlendMode::combined(ugli::ChannelBlendMode {
                    src_factor: ugli::BlendFactor::One,
                    dst_factor: ugli::BlendFactor::One,
                    equation: ugli::BlendEquation::Max,
                })),
                ..Default::default()
            },
        );

        // Flow field
        let mut fire_buffer = geng_utils::texture::attach_texture(
            &mut self.fire_flow_field_texture,
            self.context.geng.ugli(),
        );
        ugli::clear(&mut fire_buffer, Some(Rgba::TRANSPARENT_BLACK), None, None);
        let framebuffer_size = fire_buffer.size().as_f32();
        ugli::draw(
            &mut fire_buffer,
            &self.context.assets.shaders.fire_flow_field,
            ugli::DrawMode::TriangleFan,
            ugli::instanced(&self.unit_quad, &fire),
            camera.uniforms(framebuffer_size),
            ugli::DrawParameters {
                blend_mode: Some(ugli::BlendMode::combined(ugli::ChannelBlendMode {
                    src_factor: ugli::BlendFactor::One,
                    dst_factor: ugli::BlendFactor::Zero,
                    equation: ugli::BlendEquation::Add,
                })),
                ..Default::default()
            },
        );

        // Render
        let t = time.as_f32();
        ugli::draw(
            framebuffer,
            &self.context.assets.shaders.fire,
            ugli::DrawMode::TriangleFan,
            &self.unit_quad,
            ugli::uniforms! {
                u_time: t,
                u_texture: &self.fire_texture,
                u_flow_texture: &self.fire_flow_field_texture,
            },
            ugli::DrawParameters {
                blend_mode: Some(ugli::BlendMode::combined(ugli::ChannelBlendMode {
                    src_factor: ugli::BlendFactor::One,
                    dst_factor: ugli::BlendFactor::One,
                    equation: ugli::BlendEquation::Max,
                })),
                ..Default::default()
            },
        );
    }

    pub fn draw_light(
        &self,
        light: &Light,
        color: Color,
        dark_color: Color,
        beat_time: FloatTime,
        camera: &impl geng::AbstractCamera2d,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        self.draw_light_gradient(&light.collider, light.hollow, color, camera, framebuffer);

        // Waypoint visual
        let radius_max = 0.2;
        let width = 0.05;
        let beat_time = beat_time.as_f32();
        let fade_in = 0.25 * beat_time;
        let fade_out = 0.5 * beat_time;

        let t = time_to_seconds(light.closest_waypoint.0).as_f32();
        let t = (t / fade_in + 1.0).min(1.0 - t / fade_out).max(0.0);
        let radius = r32(t * radius_max);

        if radius.as_f32() < width {
            return;
        }

        let shape = match light.collider.shape {
            Shape::Circle { .. } => Shape::circle(radius),
            Shape::Line { .. } => Shape::line(radius / r32(2.0)),
            Shape::Rectangle { .. } => Shape::rectangle(vec2::splat(radius)),
        };
        let waypoint = Collider {
            shape,
            ..light.collider
        };
        self.draw_outline(&waypoint, width, dark_color, camera, framebuffer);
    }

    pub fn draw_light_gradient(
        &self,
        collider: &Collider,
        hollow_cut: R32,
        color: Color,
        camera: &impl geng::AbstractCamera2d,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let hollow_cut = hollow_cut.as_f32().clamp(-1.0, 1.0);
        let (texture, transform) = match collider.shape {
            Shape::Circle { radius } => (
                &self.context.assets.sprites.radial_gradient,
                mat3::scale_uniform(radius.as_f32()),
            ),
            Shape::Line { width } => {
                let inf = 99.0;
                (
                    &self.context.assets.sprites.linear_gradient,
                    mat3::scale(vec2(inf, width.as_f32()) / 2.0),
                )
            }
            Shape::Rectangle { width, height } => (
                &self.context.assets.sprites.square_gradient,
                mat3::scale(vec2(width.as_f32(), height.as_f32()) / 2.0),
            ),
        };
        // let texture = &*texture.texture;
        let transform = mat3::translate(collider.position.as_f32())
            * mat3::rotate(collider.rotation.map(Coord::as_f32))
            // * mat3::scale_uniform(4.0)
            * transform;

        let framebuffer_size = framebuffer.size();
        ugli::draw(
            framebuffer,
            &self.context.assets.shaders.light,
            ugli::DrawMode::TriangleFan,
            &self.unit_quad,
            (
                ugli::uniforms! {
                    u_model_matrix: transform,
                    u_color: color,
                    u_texture: texture,
                    u_hollow_cut: hollow_cut,
                },
                camera.uniforms(framebuffer_size.as_f32()),
            ),
            ugli::DrawParameters {
                blend_mode: Some(blend_additive()),
                ..default()
            },
        );
    }

    pub fn draw_telegraph(
        &self,
        collider: &Collider,
        width_multiplier: f32,
        color: Rgba<f32>,
        camera: &impl geng::AbstractCamera2d,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        self.draw_outline(
            collider,
            width_multiplier.clamp(0.01, 0.5),
            color,
            camera,
            framebuffer,
        );
    }

    pub fn draw_level_sdf(
        &self,
        level_state: &LevelState,
        camera: &impl AbstractCamera2d,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        // Lights
        for light in &level_state.lights {
            let color = if light.danger {
                THEME.danger
            } else {
                THEME.light
            };
            self.draw_light_sdf(&light.collider, light.hollow, color, camera, framebuffer);
        }
    }

    pub fn draw_light_sdf(
        &self,
        collider: &Collider,
        hollow_cut: R32,
        color: Color,
        camera: &impl geng::AbstractCamera2d,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let hollow_cut = hollow_cut.as_f32().clamp(-1.0, 1.0);
        let (texture, transform) = match collider.shape {
            Shape::Circle { radius } => (
                &self.context.assets.sprites.radial_gradient,
                mat3::scale_uniform(radius.as_f32()),
            ),
            Shape::Line { width } => {
                let inf = 99.0;
                (
                    &self.context.assets.sprites.linear_gradient,
                    mat3::scale(vec2(inf, width.as_f32()) / 2.0),
                )
            }
            Shape::Rectangle { width, height } => (
                &self.context.assets.sprites.square_gradient,
                mat3::scale(vec2(width.as_f32(), height.as_f32()) / 2.0),
            ),
        };
        // let texture = &*texture.texture;
        let transform = mat3::translate(collider.position.as_f32())
            * mat3::rotate(collider.rotation.map(Coord::as_f32))
            * transform;

        let framebuffer_size = framebuffer.size();
        ugli::draw(
            framebuffer,
            &self.context.assets.shaders.light,
            ugli::DrawMode::TriangleFan,
            &self.unit_quad,
            (
                ugli::uniforms! {
                    u_model_matrix: transform,
                    u_color: color,
                    u_texture: texture,
                    u_hollow_cut: hollow_cut,
                    u_sdf_pad: 0.75,
                },
                camera.uniforms(framebuffer_size.as_f32()),
            ),
            ugli::DrawParameters {
                blend_mode: Some(blend_max()),
                ..default()
            },
        );
    }

    fn circle_with_cut(
        &self,
        framebuffer: &mut ugli::Framebuffer,
        camera: &impl geng::AbstractCamera2d,
        transform: mat3<f32>,
        color: Color,
        cut: f32,
    ) {
        let framebuffer_size = framebuffer.size();
        ugli::draw(
            framebuffer,
            &self.context.assets.shaders.ellipse,
            ugli::DrawMode::TriangleFan,
            &self.unit_quad,
            (
                ugli::uniforms! {
                    u_model_matrix: transform,
                    u_color: color,
                    u_framebuffer_size: framebuffer_size,
                    u_inner_cut: cut,
                },
                camera.uniforms(framebuffer_size.map(|x| x as f32)),
            ),
            ugli::DrawParameters {
                blend_mode: None,
                ..Default::default()
            },
        );
    }

    fn draw_chain(
        &self,
        framebuffer: &mut ugli::Framebuffer,
        camera: &impl geng::AbstractCamera2d,
        chain: &draw2d::Chain,
    ) {
        let framebuffer_size = framebuffer.size();
        ugli::draw(
            framebuffer,
            &self.context.assets.shaders.solid,
            ugli::DrawMode::Triangles,
            &ugli::VertexBuffer::new_dynamic(self.context.geng.ugli(), chain.vertices.clone()),
            (
                ugli::uniforms! {
                    u_color: Rgba::WHITE,
                    u_framebuffer_size: framebuffer_size,
                    u_model_matrix: chain.transform,
                },
                camera.uniforms(framebuffer_size.map(|x| x as f32)),
            ),
            ugli::DrawParameters {
                blend_mode: None,
                ..Default::default()
            },
        );
    }

    fn draw_segment(
        &self,
        framebuffer: &mut ugli::Framebuffer,
        camera: &impl geng::AbstractCamera2d,
        segment: &draw2d::Segment,
    ) {
        let framebuffer_size = framebuffer.size();
        ugli::draw(
            framebuffer,
            &self.context.assets.shaders.solid,
            ugli::DrawMode::TriangleFan,
            &ugli::VertexBuffer::new_dynamic(self.context.geng.ugli(), segment.vertices.clone()),
            (
                ugli::uniforms! {
                    u_color: Rgba::WHITE,
                    u_framebuffer_size: framebuffer_size,
                    u_model_matrix: segment.transform,
                },
                camera.uniforms(framebuffer_size.map(|x| x as f32)),
            ),
            ugli::DrawParameters {
                blend_mode: None,
                ..Default::default()
            },
        );
    }

    pub fn draw_outline(
        &self,
        collider: &Collider,
        outline_width: f32,
        color: Rgba<f32>,
        camera: &impl geng::AbstractCamera2d,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        match collider.shape {
            Shape::Circle { radius } => {
                self.circle_with_cut(
                    framebuffer,
                    camera,
                    mat3::translate(collider.position.as_f32())
                        * mat3::scale_uniform(radius.as_f32()),
                    color,
                    (radius.as_f32() - outline_width) / radius.as_f32(),
                );
            }
            Shape::Line { width } => {
                let inf = 1e3; // camera.fov;
                self.draw_segment(
                    framebuffer,
                    camera,
                    &draw2d::Segment::new(
                        Segment(
                            vec2(-inf * 2.0, (width.as_f32() - outline_width) / 2.0),
                            vec2(inf * 2.0, (width.as_f32() - outline_width) / 2.0),
                        ),
                        outline_width,
                        color,
                    )
                    .rotate(collider.rotation.map(Coord::as_f32))
                    .translate(collider.position.as_f32()),
                );
                self.draw_segment(
                    framebuffer,
                    camera,
                    &draw2d::Segment::new(
                        Segment(
                            vec2(-inf * 2.0, -(width.as_f32() - outline_width) / 2.0),
                            vec2(inf * 2.0, -(width.as_f32() - outline_width) / 2.0),
                        ),
                        outline_width,
                        color,
                    )
                    .rotate(collider.rotation.map(Coord::as_f32))
                    .translate(collider.position.as_f32()),
                );
            }
            Shape::Rectangle { width, height } => {
                let [a, b, c, d] = Aabb2::ZERO
                    .extend_symmetric(vec2(width.as_f32(), height.as_f32()) / 2.0)
                    .extend_uniform(-outline_width / 2.0)
                    .corners();
                let m = (a + b) / 2.0;
                self.draw_chain(
                    framebuffer,
                    camera,
                    &draw2d::Chain::new(
                        Chain::new(vec![m, b, c, d, a, m]),
                        outline_width,
                        color,
                        1,
                    )
                    .rotate(collider.rotation.map(Coord::as_f32))
                    .translate(collider.position.as_f32()),
                );
            }
        }
    }

    pub fn draw_button(
        &self,
        button: &HoverButton,
        text: impl AsRef<str>,
        theme: &Theme,
        camera: &impl AbstractCamera2d,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let collider = button.get_relevant_collider();
        self.draw_light_gradient(&collider, r32(-1.0), theme.light, camera, framebuffer);

        if !button.is_fading() {
            self.draw_text(
                text,
                collider.position,
                TextRenderOptions::new(1.0).color(theme.dark),
                camera,
                framebuffer,
            );
        }
    }

    pub fn draw_dashed_movement(
        &self,
        chain: &[draw2d::ColoredVertex],
        options: &DashRenderOptions,
        camera: &impl AbstractCamera2d,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let vertices: Vec<_> = chain
            .windows(2)
            .flat_map(|segment| {
                let (a, b) = (segment[0], segment[1]);
                let delta = b.a_pos - a.a_pos;
                let delta_len = delta.len();
                let direction = if delta_len.approx_eq(&0.0) {
                    return None;
                } else {
                    delta / delta_len
                };
                let b = draw2d::ColoredVertex {
                    a_pos: a.a_pos + direction * options.dash_length,
                    a_color: Color::lerp(a.a_color, b.a_color, options.dash_length / delta_len),
                };
                Some(build_segment(a, b, options.width))
            })
            .flatten()
            .collect();

        let framebuffer_size = framebuffer.size();
        ugli::draw(
            framebuffer,
            &self.context.assets.shaders.solid,
            ugli::DrawMode::Triangles,
            &ugli::VertexBuffer::new_dynamic(self.context.geng.ugli(), vertices),
            (
                ugli::uniforms! {
                    u_color: Rgba::WHITE,
                    u_framebuffer_size: framebuffer_size,
                    u_model_matrix: mat3::identity(),
                },
                camera.uniforms(framebuffer_size.map(|x| x as f32)),
            ),
            ugli::DrawParameters {
                blend_mode: None,
                ..Default::default()
            },
        );
    }

    pub fn draw_dashed_chain(
        &self,
        chain: &[draw2d::ColoredVertex],
        options: &DashRenderOptions,
        camera: &impl geng::AbstractCamera2d,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let mut dash_full_left = 0.0;
        let vertices: Vec<_> = chain
            .windows(2)
            .flat_map(|segment| {
                let segment = (segment[0], segment[1]);
                let (vertices, left) = self.build_dashed_segment(segment, options, dash_full_left);
                dash_full_left = left;
                vertices
            })
            .collect();

        let framebuffer_size = framebuffer.size();
        ugli::draw(
            framebuffer,
            &self.context.assets.shaders.solid,
            ugli::DrawMode::Triangles,
            &ugli::VertexBuffer::new_dynamic(self.context.geng.ugli(), vertices),
            (
                ugli::uniforms! {
                    u_color: Rgba::WHITE,
                    u_framebuffer_size: framebuffer_size,
                    u_model_matrix: mat3::identity(),
                },
                camera.uniforms(framebuffer_size.map(|x| x as f32)),
            ),
            ugli::DrawParameters {
                blend_mode: None,
                ..Default::default()
            },
        );
    }

    /// Draws a dashed segment.
    /// Returns the unrendered length of the last dash.
    fn build_dashed_segment(
        &self,
        mut segment: (draw2d::ColoredVertex, draw2d::ColoredVertex),
        options: &DashRenderOptions,
        dash_full_left: f32,
    ) -> (Vec<draw2d::ColoredVertex>, f32) {
        let mut vertices = vec![];

        let delta = segment.1.a_pos - segment.0.a_pos;
        let delta_len = delta.len();
        let direction_norm = if delta.len().approx_eq(&0.0) {
            return (vertices, dash_full_left);
        } else {
            delta / delta_len
        };

        if dash_full_left > 0.0 {
            // Finish drawing the previous dash and offset current segment
            let dash_full_length = dash_full_left.min(delta_len);
            let dash_length = dash_full_left - options.space_length;
            if dash_length > 0.0 {
                // Finish dash
                let dash_length = dash_length.min(dash_full_length);
                let dash_end = draw2d::ColoredVertex {
                    a_pos: segment.0.a_pos + direction_norm * dash_length,
                    a_color: Color::lerp(
                        segment.0.a_color,
                        segment.1.a_color,
                        dash_length / delta_len,
                    ),
                };
                vertices.extend(build_segment(segment.0, dash_end, options.width));
            }

            // Finish space
            let dash_left = dash_full_left - dash_full_length;
            if dash_left > 0.0 {
                return (vertices, dash_left);
            }

            // Offset
            segment.0.a_pos += dash_full_length * direction_norm;
            segment.0.a_color = Color::lerp(
                segment.0.a_color,
                segment.1.a_color,
                dash_full_length / delta_len,
            );
        }

        let full_length = options.dash_length + options.space_length;

        // Recalculate delta
        let delta_len = (segment.1.a_pos - segment.0.a_pos).len();
        let dashes = (delta_len / full_length).floor() as usize;
        for i in 0..dashes {
            let dash_start = draw2d::ColoredVertex {
                a_pos: segment.0.a_pos + direction_norm * i as f32 * full_length,
                a_color: Color::lerp(
                    segment.0.a_color,
                    segment.1.a_color,
                    full_length * i as f32 / delta_len,
                ),
            };
            let dash_end = draw2d::ColoredVertex {
                a_pos: dash_start.a_pos + direction_norm * options.dash_length,
                a_color: Color::lerp(
                    segment.0.a_color,
                    segment.1.a_color,
                    (full_length * i as f32 + options.dash_length) / delta_len,
                ),
            };
            vertices.extend(build_segment(dash_start, dash_end, options.width));
        }

        let last_start = draw2d::ColoredVertex {
            a_pos: segment.0.a_pos + direction_norm * dashes as f32 * full_length,
            a_color: Color::lerp(
                segment.0.a_color,
                segment.1.a_color,
                dashes as f32 * full_length / delta_len,
            ),
        };
        let last_len = (segment.1.a_pos - last_start.a_pos).len();
        let dash_len = last_len.min(options.dash_length);
        let last_end = draw2d::ColoredVertex {
            a_pos: last_start.a_pos + direction_norm * dash_len,
            a_color: Color::lerp(
                segment.0.a_color,
                segment.1.a_color,
                (dashes as f32 * full_length + dash_len) / delta_len,
            ),
        };
        vertices.extend(build_segment(last_start, last_end, options.width));

        (vertices, full_length - last_len)
    }

    pub fn draw_player(
        &self,
        player: &Player,
        camera: &impl AbstractCamera2d,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let options = self.context.get_options();
        self.draw_player_with(&options, player, camera, framebuffer);
    }

    pub fn draw_player_with(
        &self,
        options: &Options,
        player: &Player,
        camera: &impl AbstractCamera2d,
        framebuffer: &mut ugli::Framebuffer,
    ) {
        let danger_t = player.danger_cooldown.unwrap_or(R32::ZERO);
        let danger_t = crate::util::smoothstep((danger_t.as_f32() / 0.25).clamp(0.0, 1.0));

        // Player tail
        let mut trail_point = |tail: &PlayerTail| {
            let radius = r32(options.cursor.inner_radius) * tail.lifetime.get_ratio();
            let collider = Collider::new(tail.pos, Shape::Circle { radius });
            let (in_color, mut out_color) = match tail.state {
                LitState::Dark => (THEME.danger, THEME.dark),
                LitState::Light { perfect: false } => (THEME.dark, THEME.light),
                LitState::Light { perfect: true } => (
                    THEME.dark,
                    THEME.get_color(options.graphics.lights.perfect_color),
                ),
                LitState::Danger => (THEME.light, THEME.danger),
            };
            out_color = Color::lerp(out_color, THEME.danger, danger_t);
            self.context.geng.draw2d().draw2d(
                framebuffer,
                camera,
                &draw2d::Ellipse::circle(tail.pos.as_f32(), radius.as_f32(), in_color),
            );
            self.draw_outline(&collider, 0.05, out_color, camera, framebuffer);
        };
        if options.cursor.show_trail {
            for tail in &player.tail {
                trail_point(tail);
            }
        } else if let Some(tail) = player.tail.last() {
            trail_point(tail);
        }

        // Player
        if options.cursor.show_perfect_radius {
            let size = player.collider.compute_aabb().width() / r32(2.0);
            let collider = Collider {
                shape: Shape::circle(size.max(r32(options.cursor.inner_radius))),
                ..player.collider.clone()
            };
            let mut outline_color = THEME.get_color(options.cursor.outer_color);
            outline_color = Color::lerp(outline_color, THEME.danger, danger_t);
            self.draw_outline(
                &collider,
                options.cursor.outer_radius,
                outline_color,
                camera,
                framebuffer,
            );
        }
    }

    pub fn draw_health(&self, player: &Player, theme: Theme, framebuffer: &mut ugli::Framebuffer) {
        let camera = &geng::PixelPerfectCamera;
        let screen = Aabb2::ZERO.extend_positive(framebuffer.size().as_f32());
        let font_size = screen.height() * 0.05;

        let height = font_size * 0.7;
        let y_offset = font_size * 1.5;

        let aabb = Aabb2::point(
            geng_utils::layout::aabb_pos(screen, vec2(0.5, 1.0)) - vec2(0.0, y_offset),
        )
        .extend_symmetric(vec2(14.0, 0.0) * font_size / 2.0)
        .extend_up(height);

        // Outline
        let outline_color = if let Some(t) = player.danger_cooldown {
            let t = crate::util::smoothstep((t.as_f32() / 0.25).clamp(0.0, 1.0));
            Color::lerp(theme.light, theme.danger, t)
        } else {
            theme.light
        };
        self.context.geng.draw2d().draw2d(
            framebuffer,
            camera,
            &draw2d::Quad::new(aabb.extend_uniform(font_size * 0.06), outline_color),
        );

        // Dark fill
        self.context.geng.draw2d().draw2d(
            framebuffer,
            camera,
            &draw2d::Quad::new(aabb, theme.dark),
        );

        // Health fill
        let color = match player.get_lit_state() {
            LitState::Light { .. } => crate::util::with_alpha(theme.light, 1.0),
            LitState::Dark => crate::util::with_alpha(theme.light, 0.7),
            LitState::Danger => crate::util::with_alpha(theme.danger, 0.7),
        };
        let framebuffer_size = framebuffer.size();
        let aabb = aabb.extend_symmetric(
            vec2(
                (player.health.get_ratio().as_f32() - 1.0) * aabb.width(),
                0.0,
            ) / 2.0,
        );
        let transform = mat3::translate(aabb.center()) * mat3::scale(aabb.size() / 2.0);
        ugli::draw(
            framebuffer,
            &self.context.assets.shaders.solid,
            ugli::DrawMode::TriangleFan,
            &self.unit_quad,
            (
                ugli::uniforms! {
                    u_model_matrix: transform,
                    u_color: color,
                },
                camera.uniforms(framebuffer_size.as_f32()),
            ),
            ugli::DrawParameters {
                blend_mode: None,
                ..default()
            },
        );
    }
}

pub fn blend_additive() -> ugli::BlendMode {
    ugli::BlendMode::combined(ugli::ChannelBlendMode {
        src_factor: ugli::BlendFactor::One,
        dst_factor: ugli::BlendFactor::One,
        equation: ugli::BlendEquation::Add,
    })
}

pub fn blend_max() -> ugli::BlendMode {
    ugli::BlendMode::combined(ugli::ChannelBlendMode {
        src_factor: ugli::BlendFactor::One,
        dst_factor: ugli::BlendFactor::One,
        equation: ugli::BlendEquation::Max,
    })
}

fn build_segment(
    start: draw2d::ColoredVertex,
    end: draw2d::ColoredVertex,
    width: f32,
) -> [draw2d::ColoredVertex; 6] {
    use draw2d::ColoredVertex;

    let half_width = width / 2.0;
    let normal = (end.a_pos - start.a_pos).normalize_or_zero().rotate_90();
    let a = ColoredVertex {
        a_pos: start.a_pos - normal * half_width,
        a_color: start.a_color,
    };
    let b = ColoredVertex {
        a_pos: start.a_pos + normal * half_width,
        a_color: start.a_color,
    };
    let c = ColoredVertex {
        a_pos: end.a_pos - normal * half_width,
        a_color: end.a_color,
    };
    let d = ColoredVertex {
        a_pos: end.a_pos + normal * half_width,
        a_color: end.a_color,
    };
    [a, b, c, b, d, c]
}
