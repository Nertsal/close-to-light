use super::*;

use crate::interpolation::cache::InterpolationCache;

/// A renderable state of the level at some given time.
#[derive(Debug, Clone)]
pub struct LevelState {
    /// The time at which the render has been done.
    time: Time,
    /// The time after which events are not rendered.
    ignore_after: Option<Time>,
    timing: Timing,
    pub lights: Vec<Light>,
    pub telegraphs: Vec<LightTelegraph>,
    pub waypoints: Vec<LightWaypoint>,
    pub is_finished: bool,
}

#[derive(Debug, Clone)]
pub struct LightWaypoint {
    /// The time at which the light will reach this waypoint.
    pub time: Time,
    pub light: Light,
}

impl Default for LevelState {
    fn default() -> Self {
        Self {
            time: Time::ZERO,
            ignore_after: None,
            timing: Timing::default(),
            lights: Vec::new(),
            telegraphs: Vec::new(),
            waypoints: Vec::new(),
            is_finished: false,
        }
    }
}

impl LevelState {
    /// The time at which the render has been done.
    pub fn time(&self) -> Time {
        self.time
    }

    pub fn render(
        level: &Level,
        time: Time,
        ignore_after: Option<Time>,
        mut vfx: Option<&mut Vfx>,
        reset_vfx_after_finish: bool,
        cache: &mut InterpolationCache,
    ) -> Self {
        let mut state = Self {
            time,
            ignore_after,
            timing: level.timing.clone(),
            lights: Vec::new(),
            telegraphs: Vec::new(),
            waypoints: Vec::new(),
            is_finished: true,
        };

        if let Some(vfx) = &mut vfx {
            // Reset accumulative fields
            vfx.reset();
        }

        for (i, e) in level.events.iter().enumerate() {
            state.render_event(e, Some(i), vfx.as_deref_mut(), cache);
        }

        if reset_vfx_after_finish
            && state.is_finished
            && let Some(vfx) = vfx
        {
            // Reset persistent vfx
            vfx.reset();
        }

        state
    }

    pub fn render_event(
        &mut self,
        event: &TimedEvent,
        event_id: Option<usize>,
        vfx: Option<&mut Vfx>,
        cache: &mut InterpolationCache,
    ) {
        if let Some(time) = self.ignore_after
            && event.time > time
        {
            return;
        }

        let time = self.time - event.time;
        if time < 0 {
            // The event is in the future
            self.is_finished = false;
        }

        match &event.event {
            Event::Light(light) => {
                let timing = self.timing.get_timing(event.time);
                let precede_time = seconds_to_time(timing.beat_time);
                if self.time < event.time - precede_time {
                    return;
                }
                render_light(
                    light,
                    time,
                    event_id,
                    precede_time,
                    &timing,
                    cache,
                    RenderBuffer {
                        lights: &mut self.lights,
                        telegraphs: &mut self.telegraphs,
                        waypoints: &mut self.waypoints,
                    },
                );
            }
            Event::Effect(effect) => {
                let Some(vfx) = vfx else { return };
                match effect {
                    &EffectEvent::PaletteSwap(duration) => {
                        if self.time < event.time {
                            return;
                        }
                        let t = (time as f32 / duration as f32).clamp(0.0, 1.0);
                        vfx.palette_swap.target = if t == 1.0 {
                            // After this palette swap - just invert target
                            // since a later swap event could be processed before this one
                            r32(1.0) - vfx.palette_swap.target
                        } else if vfx.palette_swap.target > r32(0.5) {
                            // Fade to normal
                            r32(1.0 - t)
                        } else {
                            // Fade to inverted
                            r32(t)
                        };
                    }
                    &EffectEvent::RgbSplit(duration) => {
                        if self.time < event.time || self.time > event.time + duration {
                            return;
                        }
                        vfx.rgb_split
                            .set(time_to_seconds(duration - time), R32::ONE);
                    }
                    &EffectEvent::CameraShake(duration, intensity) => {
                        if self.time < event.time || self.time > event.time + duration {
                            return;
                        }
                        vfx.camera_shake = vfx.camera_shake.max(intensity);
                    }
                    &EffectEvent::Saturation(duration, intensity) => {
                        if self.time < event.time || self.time > event.time + duration {
                            return;
                        }
                        vfx.saturation
                            .set(time_to_seconds(duration - time), intensity);
                    }
                    &EffectEvent::Vignette(duration, intensity) => {
                        if self.time < event.time || self.time > event.time + duration {
                            return;
                        }
                        vfx.vignette
                            .set(time_to_seconds(duration - time), intensity);
                    }
                    &EffectEvent::ScreenCurvature(duration, intensity) => {
                        if self.time < event.time || self.time > event.time + duration {
                            return;
                        }
                        vfx.curvature
                            .set(time_to_seconds(duration - time), intensity);
                    }
                    &EffectEvent::NoiseOffset(duration, intensity) => {
                        if self.time < event.time || self.time > event.time + duration {
                            return;
                        }
                        vfx.noise_offset
                            .set(time_to_seconds(duration - time), intensity);
                    }
                    &EffectEvent::Spotlight(duration, intensity) => {
                        if self.time < event.time || self.time > event.time + duration {
                            return;
                        }
                        vfx.spotlight
                            .set(time_to_seconds(duration - time), intensity);
                    }
                    EffectEvent::Camera(transform, interpolation) => {
                        if self.time < event.time {
                            let to = &mut vfx.camera_interpolation.1;
                            if to.as_ref().is_none_or(|to| event.time < to.time) {
                                *to = Some(CameraFrame {
                                    time: event.time,
                                    transform: transform.clone(),
                                });
                            }
                        } else if self.time >= event.time {
                            let from = &mut vfx.camera_interpolation.0;
                            if from.as_ref().is_none_or(|from| event.time > from.time) {
                                *from = Some(CameraFrame {
                                    time: event.time,
                                    transform: transform.clone(),
                                });
                                vfx.camera_interpolation.2 = *interpolation;
                            }
                        }
                    }
                }
            }
        }

        self.is_finished = self.is_finished && self.lights.is_empty() && self.telegraphs.is_empty();
    }
}

struct RenderBuffer<'a> {
    lights: &'a mut Vec<Light>,
    telegraphs: &'a mut Vec<LightTelegraph>,
    waypoints: &'a mut Vec<LightWaypoint>,
}

fn render_light(
    event: &LightEvent,
    relative_time: Time,
    event_id: Option<usize>,
    precede_time: Time,
    timing: &TimingPoint,
    cache: &mut InterpolationCache,
    output: RenderBuffer<'_>,
) {
    let movement = &event.movement;
    let base_light = event.instantiate(event_id);
    let base_tele = base_light.clone().into_telegraph();
    let duration = event.movement.duration();

    // Light
    if relative_time > Time::ZERO && relative_time < duration {
        let transform = cache.get_or_bake_at(&event.movement, relative_time);
        let mut main_light = base_tele.light.clone();
        main_light.collider = base_light.collider.transformed(transform);
        let (id, _, closest_time) = event.movement.closest_waypoint(relative_time);
        main_light.closest_waypoint = (closest_time - relative_time, id);
        main_light.hollow = transform.hollow;
        output.lights.push(main_light);
    }

    // Telegraph
    let relative_time = relative_time + precede_time;
    if relative_time <= duration {
        let transform = cache.get_or_bake_at(&event.movement, relative_time);
        let mut main_tele = base_tele.clone();
        main_tele.light.collider = base_light.collider.transformed(transform);
        output.telegraphs.push(main_tele);

        let mut last_pos = movement.initial.transform.translation;
        output.waypoints.extend(
            movement
                .timed_transforms()
                .take(movement.waypoints.len()) // Ignore the last position
                .skip(1) // Ignore the initial position
                .filter_map(|(_, transform, time)| {
                    let relative_time = relative_time - time;

                    // TODO: move these constants into some config
                    let radius_max = 0.2;
                    let width = 0.05;
                    let beat_time = timing.beat_time.as_f32();
                    let fade_in = 0.5 * beat_time;
                    let fade_out = 0.75 * beat_time;

                    let t = time_to_seconds(relative_time).as_f32();
                    let t = (t / fade_in + 1.0).min(1.0 - t / fade_out).max(0.0);
                    let radius = r32(t * radius_max);

                    let waypoint = (last_pos != transform.translation
                        && (Time::ZERO..seconds_to_time(r32(fade_in + fade_out)))
                            .contains(&relative_time)
                        && radius.as_f32() > width)
                        .then(|| {
                            let shape = match base_light.collider.shape {
                                Shape::Circle { .. } => Shape::circle(radius),
                                Shape::Line { .. } => Shape::line(radius / r32(2.0)),
                                Shape::Rectangle { .. } => Shape::rectangle(vec2::splat(radius)),
                            };
                            let collider = Collider {
                                shape,
                                ..base_light.collider.transformed(transform)
                            };
                            let mut light = base_light.clone();
                            light.collider = collider;
                            LightWaypoint {
                                time: relative_time - time,
                                light,
                            }
                        });
                    last_pos = transform.translation;
                    waypoint
                }),
        );
    }
}
