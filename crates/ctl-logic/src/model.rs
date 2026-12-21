use super::*;

use ctl_core::score::PauseIndicator;
use ctl_local::{CachedGroup, Leaderboard, LocalMusic};
use ctl_util::SecondOrderState;
use generational_arena::Index;

#[derive(Debug, Clone)]
pub struct PlayGroup {
    pub group_index: Index,
    pub cached: Rc<CachedGroup>,
    pub music: Option<Rc<LocalMusic>>,
}

// #[derive(Debug, Clone)]
// pub enum PlayMusic {
//     Static(Rc<LocalMusic>),
//     Streaming(MusicStreaming),
// }

#[derive(Debug, Clone)]
pub struct PlayLevel {
    // pub music: PlayMusic,
    pub group: PlayGroup,
    pub level_index: usize,
    pub level: LevelFull,
    pub config: LevelConfig,
    pub music_offset: Time,
    pub editor: bool,
    pub start_time: Time,
    pub end_time: Option<Time>,
    pub transition_button: Option<HoverButton>,
    pub showcase: bool,
}

#[derive(Debug, Clone)]
pub enum GameEvent {
    Rhythm { perfect: bool },
}

#[derive(Debug, Clone)]
pub struct HoverButton {
    pub base_collider: Collider,
    pub hover_time: Lifetime,
    pub animation: Movement,
    pub animation_unfade: Movement,
    pub force_fade: bool,
    pub force_unfade: bool,
}

impl HoverButton {
    pub fn new(collider: Collider, hover_time: impl Float) -> Self {
        Self {
            base_collider: collider,
            hover_time: Lifetime::new_zero(hover_time.as_r32()),
            animation: Movement {
                initial: WaypointInitial::new(seconds_to_time(0.5), TransformLight::scale(2.25)),
                waypoints: vec![Waypoint::scale(seconds_to_time(0.25), 5.0)].into(),
                last: TransformLight::scale(75.0),
            },
            animation_unfade: Movement {
                initial: WaypointInitial::new(seconds_to_time(0.5), TransformLight::scale(0.0)),
                waypoints: vec![].into(),
                last: TransformLight::scale(75.0),
            },
            force_fade: false,
            force_unfade: false,
        }
    }

    /// Returns the collider that should be currently active,
    /// based on the current hover_time and the set animation.
    pub fn get_relevant_collider(&self) -> Collider {
        let t = self.hover_time.get_ratio();
        let animation = if self.force_unfade {
            &self.animation_unfade
        } else {
            &self.animation
        };
        let scale = animation.get(seconds_to_time(t)).scale;
        self.base_collider
            .transformed(TransformLight { scale, ..default() })
    }

    /// Whether is button is now fading, i.e. going to finish its animation regardless of input.
    pub fn is_fading(&self) -> bool {
        // TODO: more custom
        self.hover_time.get_ratio().as_f32() > 0.6
    }

    pub fn reset(&mut self) {
        self.force_fade = false;
        self.hover_time.set_ratio(FloatTime::ZERO);
    }

    pub fn update(&mut self, hovering: bool, delta_time: FloatTime) {
        let scale = if self.force_unfade {
            -1.0
        } else if self.is_fading() {
            self.force_fade = false;
            1.0
        } else if self.force_fade {
            3.0
        } else if hovering {
            1.0
        } else {
            -1.0
        };
        let dt = r32(scale) * delta_time;
        self.hover_time.change(dt);
    }
}

#[derive(Debug, Clone)]
pub enum State {
    /// Wait for the player to hover the light and some additional time.
    Starting {
        /// Time until we can start the game.
        start_timer: FloatTime,
    },
    Playing,
    Lost {
        /// The time of death.
        death_time_ms: Time,
    },
    Finished,
}

impl State {
    pub fn started(&self) -> bool {
        !matches!(self, Self::Starting { .. })
    }

    /// Returns `true` when the player finished or lost the level.
    pub fn ended(&self) -> bool {
        matches!(self, Self::Lost { .. } | Self::Finished)
    }
}

pub enum Transition {
    LoadLeaderboard { submit_score: bool },
    Exit,
}

#[derive(Debug, Clone)]
pub struct Rhythm {
    /// Position where the rhythm occured.
    pub position: vec2<Coord>,
    /// Time since the beat.
    pub time: Bounded<Time>,
    /// Whether player input was perfect at the beat.
    pub perfect: bool,
}

/// 2-dimensional camera with interpolation.
#[derive(Debug, Clone)]
pub struct Camera {
    pub center: SecondOrderState<vec2<Coord>>,
    pub rotation: SecondOrderState<Angle<Coord>>,
    pub zoom: SecondOrderState<Coord>,
    pub shake: vec2<Coord>,
}

impl Camera {
    pub fn as_camera2d(&self) -> Camera2d {
        Camera2d {
            center: (self.center.current + self.shake).as_f32(),
            rotation: self.rotation.current.map(Float::as_f32),
            fov: Camera2dFov::Cover {
                width: 17.778,
                height: 10.0,
                scale: self.zoom.current.as_f32().clamp(0.1, 10.0).recip(),
            },
        }
    }

    pub fn update(&mut self, delta_time: FloatTime) {
        self.center.update(delta_time.as_f32());
        self.rotation.update(delta_time.as_f32());
        self.zoom.update(delta_time.as_f32());
        self.shake *= r32(0.5);
    }

    pub fn shake(&mut self, amplitude: Coord) {
        self.shake +=
            Angle::from_degrees(r32(thread_rng().gen_range(0.0..=360.0))).unit_vec() * amplitude;
    }
}

impl AbstractCamera2d for Camera {
    fn view_matrix(&self) -> mat3<f32> {
        self.as_camera2d().view_matrix()
    }
    fn projection_matrix(&self, framebuffer_size: vec2<f32>) -> mat3<f32> {
        self.as_camera2d().projection_matrix(framebuffer_size)
    }
}

#[derive(Debug, Clone)]
pub struct FireParticle {
    pub position: vec2<Coord>,
    pub velocity: vec2<Coord>,
    pub size: Coord,
    pub danger: bool,
}

pub struct Model {
    pub context: Context,
    pub transition: Option<Transition>,
    pub leaderboard: Leaderboard,
    pub interpolation_cache: InterpolationCache,

    pub camera: Camera,
    pub player: Player,
    /// Whether the cursor clicked last frame.
    pub cursor_clicked: bool,
    pub vfx: Vfx,
    pub fire: Vec<FireParticle>,

    pub music_offset: Time,
    /// The level being played. Not changed, apart from music being played.
    pub level: PlayLevel,
    /// Current state of the level.
    pub level_state: LevelState,
    pub state: State,
    pub score: Score,
    /// Button that was used to transition into the game.
    pub transition_button: Option<HoverButton>,

    /// List collected rhythm (event_id, waypoint_id)
    /// with times of their collection.
    pub recent_rhythm: HashMap<(usize, WaypointId), Time>,
    /// Waypoint rhythms tracking player accuracy.
    pub rhythms: Vec<Rhythm>,
    /// Times when the game was paused.
    pub pauses: Vec<PauseIndicator>,

    /// Real time that has passed since the level was opened.
    pub real_time: FloatTime,
    /// Time since the last state change.
    pub switch_time: FloatTime,
    /// Time since the level was started playing.
    pub play_time: FloatTime,
    /// Current exact play time in milliseconds.
    pub play_time_ms: Time,
    /// Time since the level started playing, counting towards level completion.
    pub completion_time: FloatTime,
    /// Restart and Exit buttons timer.
    pub button_time: FloatTime,
    /// Whether Restart and Exit buttons are activated.
    pub buttons_active: bool,

    // for Lost/Finished state
    pub restart_button: HoverButton,
    pub exit_button: HoverButton,
}

impl Model {
    pub fn new(context: Context, level: PlayLevel, leaderboard: Leaderboard) -> Self {
        let start_time = level.start_time;
        let mut model = Self::empty(context, level);
        if let Some(player) = &*leaderboard.get_user() {
            model.player.info = UserInfo {
                id: player.id,
                name: player.name.clone(),
            };
        }
        model.leaderboard = leaderboard;

        model.init(start_time);
        model
    }

    pub fn empty(context: Context, mut level: PlayLevel) -> Self {
        context.music.stop();
        let options = context.get_options();
        level.config.validate();
        Self {
            transition: None,
            leaderboard: Leaderboard::empty(
                &context.geng,
                &context.local.fs,
                &context.achievements,
            ),
            context,
            interpolation_cache: InterpolationCache::new(),

            camera: default_camera(),
            player: Player::new(
                Collider::new(
                    vec2::ZERO,
                    Shape::Circle {
                        radius: level.config.player.radius,
                    },
                ),
                level.config.health.max,
            ),
            cursor_clicked: false,
            vfx: Vfx::new(),
            fire: Vec::new(),

            music_offset: seconds_to_time(r32(options.gameplay.music_offset * 1e-3))
                + level.group.cached.local.data.music_offset,
            level_state: LevelState::default(),
            state: State::Starting {
                start_timer: FloatTime::ZERO, // reset during init
            },
            score: Score::new(level.config.modifiers.multiplier()),

            recent_rhythm: HashMap::new(),
            rhythms: Vec::new(),
            pauses: Vec::new(),

            real_time: FloatTime::ZERO,
            switch_time: FloatTime::ZERO,
            play_time: FloatTime::ZERO,
            play_time_ms: Time::ZERO,
            completion_time: FloatTime::ZERO,
            button_time: FloatTime::ZERO,
            buttons_active: false,

            restart_button: HoverButton::new(
                Collider::new(vec2(-3.0, 0.0).as_r32(), Shape::Circle { radius: r32(1.0) }),
                2.0,
            ),
            exit_button: HoverButton::new(
                Collider::new(vec2(-7.6, 3.7).as_r32(), Shape::Circle { radius: r32(0.6) }),
                3.0,
            ),

            transition_button: level.transition_button.clone(),
            level,
        }
    }
}

pub fn default_camera() -> Camera {
    Camera {
        center: SecondOrderState::new(5.0, 1.0, 0.0, vec2::ZERO),
        rotation: SecondOrderState::new(5.0, 1.0, 0.0, Angle::ZERO),
        zoom: SecondOrderState::new(5.0, 1.0, 0.0, r32(1.0)),
        shake: vec2::ZERO,
    }
}
