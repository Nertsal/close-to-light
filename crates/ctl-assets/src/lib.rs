mod options;

pub use self::options::*;

use std::path::PathBuf;

use ctl_core::{
    model::{DifficultyMode, LightMode, ScoreGrade},
    prelude::{Color, Modifier},
    types::FloatTime,
};
pub use ctl_font::Font;
use ctl_render_core::SubTexture;
use geng::prelude::*;
use geng_utils::gif::GifFrame;

#[derive(geng::asset::Load)]
pub struct LoadingAssets {
    #[load(path = "sprites/title.png", options(filter = "ugli::Filter::Nearest"))]
    pub title: ugli::Texture,
    #[load(path = "fonts/pixel")]
    pub font: Font,
    #[load(load_with = "load_gif(&manager, &base_path.join(\"sprites/loading_background.gif\"))")]
    pub background: Vec<GifFrame>,
    #[load(path = "shaders/replace_colors.glsl")]
    pub shader_background: ugli::Program,
    #[load(path = "shaders/crt.glsl")]
    pub shader_crt: Rc<ugli::Program>,
    #[load(path = "shaders/noise_effects.glsl")]
    pub shader_noise_effects: Rc<ugli::Program>,
    #[load(path = "shaders/color_correction.glsl")]
    pub shader_color_correction: Rc<ugli::Program>,
    #[load(path = "shaders/masked_sdf.glsl")]
    pub shader_masked_sdf: Rc<ugli::Program>,
}

fn load_gif(
    manager: &geng::asset::Manager,
    path: &std::path::Path,
) -> geng::asset::Future<Vec<GifFrame>> {
    let manager = manager.clone();
    let path = path.to_owned();
    async move {
        geng_utils::gif::load_gif(
            &manager,
            &path,
            geng_utils::gif::GifOptions {
                frame: geng::asset::TextureOptions {
                    filter: ugli::Filter::Nearest,
                    ..Default::default()
                },
            },
        )
        .await
    }
    .boxed_local()
}

#[derive(geng::asset::Load)]
pub struct Assets {
    pub sounds: Sounds,
    pub sprites: Sprites,
    pub atlas: Rc<SpritesAtlas>,
    pub dither: DitherAssets,
    pub shaders: Shaders,
    pub fonts: Fonts,
    #[load(path = "closetolight.mp3")]
    pub main_music: Rc<geng::Sound>,
}

#[derive(geng::asset::Load)]
pub struct Fonts {
    // pub default: Rc<Font>,
    pub pixel: Rc<Font>,
}

#[derive(geng::asset::Load)]
pub struct Sounds {
    pub ui_hover: Rc<geng::Sound>,
    pub ui_click: Rc<geng::Sound>,
    pub tick: Rc<geng::Sound>,
}

#[derive(geng::asset::Load)]
pub struct Sprites {
    pub title: PixelTexture,
    pub title2: PixelTexture,
    pub linear_gradient: ugli::Texture,
    pub radial_gradient: ugli::Texture,
    pub square_gradient: ugli::Texture,
    pub border: PixelTexture,
    pub border_thin: PixelTexture,
    pub border_thinner: PixelTexture,
    pub fill: PixelTexture,
    pub fill_thin: PixelTexture,
    pub fill_thinner: PixelTexture,
    pub circle: PixelTexture,
}

ctl_derive::texture_atlas!(pub SpritesAtlas {
    white,
    title,
    button_next,
    button_next_hollow,
    button_prev,
    button_prev_hollow,
    button_close,
    button_confirm,
    border,
    border_thin,
    border_thinner,
    fill,
    fill_thin,
    fill_thinner,
    completion_striped,
    completion_plus,
    completion_plus_plus,
    circle,
    circle_outline,
    help,
    reset,
    head,
    edit,
    download,
    goto,
    trash,
    settings,
    discord,
    steam,
    star,
    local,
    dotdotdot,
    arrow_up,
    arrow_down,
    arrow_left,
    arrow_right,
    play,
    pause,
    confirm,
    discard,
    loading,
    value_knob,
    dropdown,
    pin,
    copy,
    paste,

    volume_mute,

    mod_nofail,
    mod_sudden,
    mod_hidden,
    mod_touch,
    mod_half_time,
    mod_double_time,
    mod_flashlight,
    mod_spotlight,
    mod_candle,
    mod_laser,
    mod_solar,

    light,
    wrench,
    all,
    plus,
    import,

    badge_mapper,
    badge_musician,

    grade_sss,
    grade_ss,
    grade_s,
    grade_a,
    grade_b,
    grade_c,
    grade_d,
    grade_f,
    grade_back,
    grade_back_score,

    timeline: {
        arrow,
        current_arrow,
        dots,
        waypoint,
        time_mark,

        metronome,
        rgb_split,
        palette_swap,
        shake,
        saturation,
        vignette,
        curvature,
        noise,
        camera,

        circle,
        circle_fill,
        square,
        square_fill,
        triangle,
        triangle_fill,

        tick_big,
        tick_mid,
        tick_smol,
        tick_tiny
    }
});

#[derive(geng::asset::Load)]
pub struct Shaders {
    /// A solid color.
    pub solid: Rc<ugli::Program>,
    /// Light gradient based on the texture.
    pub light: Rc<ugli::Program>,
    /// Mask parts of the texture.
    pub masked: Rc<ugli::Program>,
    pub masked_sdf: Rc<ugli::Program>,
    /// Textured rendering.
    pub texture: Rc<ugli::Program>,
    /// Ellipse.
    pub ellipse: Rc<ugli::Program>,
    /// Textured rendering with z_index.
    pub texture_ui: Rc<ugli::Program>,
    pub radial_texture: Rc<ugli::Program>,
    pub color_quad_hsl: Rc<ugli::Program>,
    /// CRT screen shader.
    pub crt: Rc<ugli::Program>,
    /// Chromatic abberation and lateral noise.
    pub noise_effects: Rc<ugli::Program>,
    /// Post processing color correction stuff.
    pub color_correction: Rc<ugli::Program>,
    /// Particles for fire effect.
    pub fire_particles: Rc<ugli::Program>,
    /// Flow field for fire effect.
    pub fire_flow_field: Rc<ugli::Program>,
    /// Fire screen shader (masked).
    pub fire: Rc<ugli::Program>,
}

#[derive(geng::asset::Load)]
pub struct DitherAssets {
    /// Dither postprocess shader
    pub dither_shader: ugli::Program,
    #[load(postprocess = "dither_pattern")]
    pub dither1: ugli::Texture,
    #[load(postprocess = "dither_pattern")]
    pub dither2: ugli::Texture,
    #[load(postprocess = "dither_pattern")]
    pub dither3: ugli::Texture,
}

#[derive(Clone)]
pub struct PixelTexture {
    pub path: PathBuf,
    pub texture: Rc<ugli::Texture>,
}

impl Deref for PixelTexture {
    type Target = ugli::Texture;

    fn deref(&self) -> &Self::Target {
        &self.texture
    }
}

impl Debug for PixelTexture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PixelTexture")
            .field("path", &self.path)
            .field("texture", &"<texture data>")
            .finish()
    }
}

impl geng::asset::Load for PixelTexture {
    type Options = <ugli::Texture as geng::asset::Load>::Options;

    fn load(
        manager: &geng::asset::Manager,
        path: &std::path::Path,
        options: &Self::Options,
    ) -> geng::asset::Future<Self> {
        let path = path.to_owned();
        let texture = ugli::Texture::load(manager, &path, options);
        async move {
            let mut texture = texture.await?;
            texture.set_filter(ugli::Filter::Nearest);
            Ok(Self {
                path,
                texture: Rc::new(texture),
            })
        }
        .boxed_local()
    }

    const DEFAULT_EXT: Option<&'static str> = Some("png");
}

fn dither_pattern(texture: &mut ugli::Texture) {
    texture.set_wrap_mode(ugli::WrapMode::Repeat);
    texture.set_filter(ugli::Filter::Nearest);
}

impl Assets {
    pub async fn load(manager: &geng::asset::Manager) -> anyhow::Result<Self> {
        geng::asset::Load::load(manager, &run_dir().join("assets"), &())
            .await
            .context("failed to load assets")
    }

    pub fn get_modifier(&self, modifier: Modifier) -> Option<SubTexture> {
        match modifier {
            Modifier::NoFail => Some(self.atlas.mod_nofail()),
            Modifier::Sudden => Some(self.atlas.mod_sudden()),
            Modifier::Hidden => Some(self.atlas.mod_hidden()),
            Modifier::Touch => Some(self.atlas.mod_touch()),
            Modifier::TimeScale(scale) => {
                if scale < FloatTime::ONE {
                    Some(self.atlas.mod_half_time())
                } else {
                    Some(self.atlas.mod_double_time())
                }
            }
            Modifier::LightMode(LightMode::Flashlight) => Some(self.atlas.mod_flashlight()),
            Modifier::LightMode(LightMode::Spotlight) => Some(self.atlas.mod_spotlight()),
            Modifier::Difficulty(DifficultyMode::Candle) => Some(self.atlas.mod_candle()),
            Modifier::Difficulty(DifficultyMode::Normal) => None,
            Modifier::Difficulty(DifficultyMode::Laser) => Some(self.atlas.mod_laser()),
            Modifier::Difficulty(DifficultyMode::Solar) => Some(self.atlas.mod_solar()),
        }
    }

    pub fn get_grade(&self, grade: ScoreGrade) -> SubTexture {
        match grade {
            ScoreGrade::F => self.atlas.grade_f(),
            ScoreGrade::D => self.atlas.grade_d(),
            ScoreGrade::C => self.atlas.grade_c(),
            ScoreGrade::B => self.atlas.grade_b(),
            ScoreGrade::A => self.atlas.grade_a(),
            ScoreGrade::S => self.atlas.grade_s(),
            ScoreGrade::SS => self.atlas.grade_ss(),
            ScoreGrade::SSS => self.atlas.grade_sss(),
        }
    }
}
