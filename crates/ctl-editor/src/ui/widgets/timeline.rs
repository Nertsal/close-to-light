// Timeline Selection Logic
// input states
// 1. idle - nothing selected
//   - start dragging to create a selection area or just select a singular item
//     no movement happens during selection
// 2. single event selected
//    this event is displayed at the bottom of the timeline so it is always visible
//    a highlight bar is shown below the timeline
//    - selecting an area has to preserve the positioning of elements,
//      so until the selection is confirmed, the single selected event is at the bottom of the timeline

use super::*;

use crate::{Change, EditorAction, HistoryLabel, LevelAction, LevelEditor, LightId};

use std::collections::BTreeMap;

use ctl_render_core::SubTexture;
use ctl_util::SecondOrderState;
use num_rational::Ratio;

const LIGHT_LINE_WIDTH: f32 = 16.0;
const LIGHT_LINE_SPACE: f32 = 4.0;

// TODO: unmagic constant - max click shake distance and duration
const MAX_CLICK_DISTANCE: f32 = 25.0;
const MAX_CLICK_DURATION: f32 = 0.5;

pub struct TimelineWidget {
    cursor_pos: vec2<f32>,
    expansion: SecondOrderState<f32>,
    /// The whole allocated position including the side panels.
    pub allocated_position: WidgetState,
    pub left_panel: WidgetState,
    pub right_panel: WidgetState,
    /// Interactive position of the moving timeline itself.
    pub state: WidgetState,
    pub ceiling: WidgetState,
    pub extra_line: WidgetState,
    pub lights_line: WidgetState,
    pub main_line: WidgetState,
    pub highlight_line: WidgetState,
    highlight_bar: Option<HighlightBar>,
    dots: Vec<vec2<f32>>,
    marks: Vec<(vec2<f32>, Color)>,
    /// Ticks with position and subdivision indicator used to select color and texture.
    ticks: Vec<(vec2<f32>, i64)>,
    selection_area: Option<Aabb2<f32>>,

    /// Pixels per unit.
    ppu: f32,
    /// Render scale in pixels per time unit.
    scale: f32,
    /// The scrolloff in exact time.
    scroll: Time,
    raw_current_time: Time,
    raw_target_time: Time,

    cached_music: Option<Rc<ctl_local::LocalMusic>>,
    music_waveform: Vec<vec2<f32>>,
    music_offset: Time,
}

struct HighlightBar {
    from_time: Time,
    from: vec2<f32>,
    to_time: Time,
    to: vec2<f32>,
}

impl Default for TimelineWidget {
    fn default() -> Self {
        Self::new()
    }
}

impl TimelineWidget {
    pub fn new() -> Self {
        Self {
            cursor_pos: vec2::ZERO,
            expansion: SecondOrderState::new(3.0, 1.0, 1.0, 0.0),
            allocated_position: WidgetState::new(),
            left_panel: WidgetState::new(),
            right_panel: WidgetState::new(),
            state: WidgetState::new(),
            ceiling: WidgetState::new(),
            extra_line: WidgetState::new(),
            lights_line: WidgetState::new(),
            main_line: WidgetState::new(),
            highlight_line: WidgetState::new(),
            highlight_bar: None,
            dots: Vec::new(),
            marks: Vec::new(),
            ticks: Vec::new(),
            selection_area: None,

            ppu: 2.0,
            scale: 0.5,
            scroll: Time::ZERO,
            raw_current_time: Time::ZERO,
            raw_target_time: Time::ZERO,

            cached_music: None,
            music_waveform: Vec::new(),
            music_offset: 0,
        }
    }

    pub fn rescale(&mut self, new_scale: f32) {
        if new_scale.approx_eq(&0.0) {
            return;
        }

        self.scale = new_scale;
    }

    // pub fn auto_scale(&mut self, max_beat: Time) {
    //     let scale = self.state.position.width() / max_beat.as_f32().max(1.0);
    //     self.scale = scale;
    // }

    pub fn visible_scroll(&self) -> Time {
        (self.state.position.width() / self.scale) as Time
    }

    pub fn visible_range(&self) -> (Time, Time) {
        let visible_scroll = self.visible_scroll() / 2;
        (-self.scroll - visible_scroll, -self.scroll + visible_scroll)
    }

    pub fn update_time(&mut self, current_beat: Time, target_beat: Time) {
        self.raw_current_time = current_beat;
        self.raw_target_time = target_beat;
        self.scroll = -current_beat;
    }

    fn reload(
        &mut self,
        context: &UiContext,
        editor: &Editor,
        level_editor: &LevelEditor,
        actions: &mut Vec<EditorStateAction>,
    ) {
        let atlas = &context.context.assets.atlas;
        let theme = context.theme();

        if let Some(level_music) = &level_editor.static_level.group.music
            && self
                .cached_music
                .as_ref()
                .is_none_or(|cached| !Rc::ptr_eq(cached, level_music))
        {
            self.cached_music = Some(level_music.clone());
            self.music_waveform = build_waveform(
                &level_music.sound.get_channel_data(0),
                level_music.sound.sample_rate(),
            );
        }
        self.music_offset = editor.group.cached.local.data.music_offset;

        // Selection mode for clicking on the icons on the timeline
        let selection_mode = if context.mods.shift {
            SelectMode::Toggle
        } else {
            SelectMode::Set
        };
        let multi_select_mode = context.mods.shift;

        let enable_beat_snap = !context.mods.ctrl;
        let beat_snap = level_editor.beat_snap;

        let select_single_thing = if let Some(area) = self.selection_area
            && area.bottom_left() == area.top_right()
            && context.mods.shift
            && !context.cursor.left.down
            && context.cursor.left.was_down
        {
            // Just released the timeline selection with shift mode - select the hovered thing
            true
        } else {
            false
        };

        let mut extra_selection = Selection::Empty;
        let selection_area = editor.drag.as_ref().and_then(|drag| {
            if let DragTarget::SelectionAreaTimeline { .. } = drag.target {
                Some(Aabb2::from_corners(
                    drag.from_screen,
                    context.cursor.position,
                ))
            } else {
                None
            }
        });
        self.selection_area = selection_area;

        let original_selection = if let Some(drag) = &editor.drag
            && let DragTarget::SelectionAreaTimeline { original } = &drag.target
        {
            original
        } else {
            &level_editor.selection
        };
        // Waypoints view when light is single selected (confirmed, so not in selection drag)
        let select_inside_light = if selection_area.is_some() {
            if let Some(drag) = &editor.drag
                && let DragTarget::SelectionAreaTimeline { original } = &drag.target
            {
                original.light_single()
            } else {
                None
            }
        } else {
            level_editor.selection.light_single()
        };

        let selectable = |idx: EditorEventIdx, widget: &WidgetState, selection: &mut Selection| {
            if let Some(area) = selection_area
                && area.contains(widget.position.center())
            {
                let single = match idx {
                    EditorEventIdx::Event(idx) => {
                        if let Some(event) = level_editor.level.events.get(idx)
                            && let Event::Light(_) = event.event
                        {
                            Selection::Lights(vec![LightId { event: idx }])
                        } else {
                            Selection::Events(vec![TopLevelEventIdx::Event(idx)])
                        }
                    }
                    EditorEventIdx::Waypoint(light_id, waypoint_id) => {
                        Selection::Waypoints(light_id, vec![waypoint_id])
                    }
                    EditorEventIdx::Timing(idx) => {
                        Selection::Events(vec![TopLevelEventIdx::Timing(idx)])
                    }
                };
                selection.merge(single);
            }
        };

        // from time to screen position
        let render_at = |center: vec2<f32>, time: Time| {
            let size = (vec2::splat(18.0) * self.ppu).map(|x| x.round() as usize);
            let pos = (time + self.scroll) as f32 * self.scale;
            let pos = center + vec2(pos, 0.0);
            ctl_util::pixel_perfect_aabb_direct(pos, vec2(0.5, 0.5), size.as_f32())
        };
        let render_time = |line: &WidgetState, time: Time| render_at(line.position.center(), time);
        let render_light = |time: Time, i: usize| {
            let pos = self.lights_line.position.align_pos(vec2(0.5, 0.0))
                + vec2(
                    0.0,
                    (LIGHT_LINE_WIDTH * 0.5 + ((LIGHT_LINE_WIDTH + LIGHT_LINE_SPACE) * i as f32))
                        * self.ppu,
                );
            render_at(pos, time)
        };

        // from screen position to time
        let unrender_time = |pos: f32| {
            ((pos - self.main_line.position.center().x) / self.scale).round() as Time - self.scroll
        };

        // Check highlight bounds
        if selection_area.is_none()
            || (select_inside_light.is_some() || original_selection.single().is_some())
        {
            let light_selection = original_selection
                .light_single()
                .and_then(|id| level_editor.level.events.get(id.event))
                .and_then(|event| {
                    if let Event::Light(light) = &event.event {
                        let from_time = event.time;
                        let from = render_time(&self.highlight_line, from_time).center();
                        let to_time = event.time + light.movement.duration();
                        let to = render_time(&self.highlight_line, to_time).center();
                        Some(HighlightBar {
                            from_time,
                            from,
                            to_time,
                            to,
                        })
                    } else {
                        None
                    }
                });
            self.highlight_bar = light_selection.or_else(|| {
                original_selection
                    .single()
                    .and_then(|id| match id {
                        EditorEventIdx::Event(id) => {
                            let event = level_editor.level.events.get(id)?;
                            let duration = match &event.event {
                                Event::Light(_) => None,
                                Event::Effect(effect) => Some(effect.duration().unwrap_or(0)),
                            }?;
                            Some((event.time, duration))
                        }
                        EditorEventIdx::Timing(id) => {
                            let event = level_editor.level.timing.points.get(id)?;
                            Some((event.time, 0))
                        }
                        EditorEventIdx::Waypoint(..) => None,
                    })
                    .map(|(time, duration)| {
                        let from_time = time;
                        let from = render_time(&self.highlight_line, from_time).center();
                        let to_time = time + duration;
                        let to = render_time(&self.highlight_line, to_time).center();
                        HighlightBar {
                            from_time,
                            from,
                            to_time,
                            to,
                        }
                    })
            });
        } else {
            self.highlight_bar = None;
        }

        let timeline_tick =
            |size: vec2<f32>,
             pos: vec2<f32>,
             texture: SubTexture,
             actions: &mut Vec<EditorStateAction>,
             while_pressed: &mut dyn FnMut(&mut Vec<EditorStateAction>, Time),
             on_release: &mut dyn FnMut(&mut Vec<EditorStateAction>)| {
                if !self.state.position.contains(pos) {
                    return;
                }
                let position = Aabb2::point(pos).extend_symmetric(size / 2.0);
                let tick = context.state.get_or(self.state.id, || {
                    // TODO: somehow mask this with other stuff
                    IconButtonWidget::new(texture)
                        .highlight(HighlightMode::Color(ThemeColor::Highlight))
                });
                tick.update(position, context, self.ppu);
                context.update_focus(tick.state.hovered);
                if tick.state.mouse_left.pressed.is_some() {
                    let mut target = unrender_time(context.cursor.position.x);
                    target = level_editor.level.timing.snap_to_beat(target, beat_snap);
                    while_pressed(actions, target);
                }
                if tick.state.mouse_left.just_released {
                    on_release(actions);
                }
            };

        // Render events on the timeline
        const OVERLAP_MARGIN: Time = 6;
        let mut occupied = BTreeMap::new();
        fn get_occupied<'a>(
            level_editor: &LevelEditor,
            map: &'a mut BTreeMap<Time, usize>,
            time: Time,
        ) -> std::collections::btree_map::Entry<'a, Time, usize> {
            let beat_aligned = level_editor
                .level
                .timing
                .snap_to_beat(time, BeatTime::SIXTEENTH);
            let key = if (beat_aligned - time).abs() <= OVERLAP_MARGIN {
                beat_aligned
            } else {
                time
            };
            map.entry(key)
        }

        self.dots.clear();
        let focus = {
            let mut focus = context.can_focus.borrow_mut();
            let f = *focus;
            *focus = self.state.hovered;
            f
        };
        let can_focus = context.can_focus();
        let visible_scroll = self.visible_scroll();

        let regular_event = |event_i: TopLevelEventIdx,
                             event_time: Time,
                             event_duration: Time,
                             texture: SubTexture,
                             selection: &mut Selection,
                             actions: &mut Vec<EditorStateAction>,
                             occupied: &mut BTreeMap<i64, usize>,
                             dots: &mut Vec<vec2<f32>>| {
            let is_selected_temp = level_editor.selection.is_selected(event_i.into());
            let is_selected_confirmed = original_selection.is_selected(event_i.into());
            let is_selected_single = original_selection.is_single(event_i.into());

            let overlapped = if !is_selected_single {
                let on_top_of_highlight = self.highlight_bar.as_ref().is_some_and(|bar| {
                    (bar.from_time - OVERLAP_MARGIN..=bar.to_time + OVERLAP_MARGIN)
                        .contains(&event_time)
                });
                *get_occupied(level_editor, occupied, event_time)
                    .and_modify(|x| *x += 1)
                    .or_insert(if on_top_of_highlight { 1 } else { 0 })
            } else {
                if self.highlight_bar.is_none() {
                    // if this event does not get a highlight bar (e.g. timing point)
                    // then the overlap need to be adjusted manually
                    get_occupied(level_editor, occupied, event_time)
                        .and_modify(|x| *x += 1)
                        .or_insert(0);
                }
                0
            };

            let mut is_hovered = false;
            let visible = (event_time + self.scroll).abs() < visible_scroll / 2;
            if visible && overlapped as f32 <= self.expansion.current + 0.9 {
                let position = render_light(event_time, overlapped).center();
                let position = Aabb2::point(position).extend_uniform(5.0 * self.ppu);
                let icon = context.state.get_or(self.state.id, || {
                    IconButtonWidget::new(atlas.timeline_metronome())
                });
                icon.texture = texture;
                icon.update(position, context, self.ppu);
                context.update_focus(icon.state.hovered);
                is_hovered = is_hovered || icon.state.hovered;
                icon.color = ThemeColor::Light;
                if is_selected_temp {
                    icon.bg_color = ThemeColor::Highlight;
                } else {
                    icon.bg_color = ThemeColor::Dark;
                }
                if icon.state.mouse_left.just_pressed && !multi_select_mode
                    || select_single_thing && icon.state.hovered
                {
                    let ids = if is_selected_confirmed {
                        level_editor.selection.to_editor_events()
                    } else {
                        vec![event_i.into()]
                    };
                    let targets = ids
                        .into_iter()
                        .filter_map(|id| Some((id, editor_event_time(id, level_editor)?)))
                        .collect();
                    if multi_select_mode {
                        // Toggle selection
                        actions
                            .push(LevelAction::SelectEvent(selection_mode, vec![event_i]).into());
                    } else if is_selected_confirmed {
                        // Drag whole selection
                        actions.push(EditorStateAction::StartDrag(DragTarget::TimelineEvent {
                            initial_time: event_time,
                            targets,
                        }));
                    } else {
                        // Drag single light
                        actions.extend([
                            LevelAction::SelectEvent(SelectMode::Set, vec![event_i]).into(),
                            EditorStateAction::StartDrag(DragTarget::TimelineEvent {
                                initial_time: event_time,
                                targets,
                            }),
                        ]);
                    }
                }
                selectable(event_i.into(), &icon.state, selection);
            }

            if is_selected_single || is_hovered {
                // Dots
                let last_dot_time = event_time;
                let time = event_time + event_duration;

                // TODO: variable timing within this segment
                let timing = level_editor.level.timing.get_timing(event_time);

                let resolution = 4.0; // Ticks per beat
                let step = timing.beat_time / r32(resolution);
                let ds = ((time_to_seconds(time - last_dot_time) / step).as_f32() + 0.1).floor()
                    as usize;
                let overlapped = if is_selected_confirmed { 0 } else { overlapped };
                let ds = (0..=ds)
                    .map(|i| {
                        let time = last_dot_time + seconds_to_time(step * r32(i as f32));
                        render_light(time, overlapped).center()
                    })
                    .filter(|&pos| self.state.position.contains(pos));

                dots.extend(ds);
            }
        };

        // Update drag
        if let Some(drag) = &editor.drag
            && drag.moved
            && let DragTarget::TimelineEvent {
                initial_time,
                targets: drag_ids,
            } = &drag.target
        {
            // Release drag
            if !can_focus || !context.cursor.left.down {
                actions.push(EditorStateAction::EndDrag);
                if (context.cursor.position - drag.from_screen).len_sqr() < MAX_CLICK_DISTANCE
                    && (context.real_time - drag.from_real_time.as_f32()).abs() < MAX_CLICK_DURATION
                {
                    // short click
                } else {
                    actions.push(LevelAction::Deselect.into());
                }
                return;
            }

            let mut cursor_time = unrender_time(context.cursor.position.x);
            if enable_beat_snap {
                cursor_time = if let Some(timing_i) = drag_ids.iter().find_map(|(id, _)| {
                    if let EditorEventIdx::Timing(i) = id {
                        Some(*i)
                    } else {
                        None
                    }
                }) {
                    level_editor
                        .level
                        .timing
                        .snap_to_beat_without(timing_i, cursor_time, beat_snap)
                } else {
                    level_editor
                        .level
                        .timing
                        .snap_to_beat(cursor_time, beat_snap)
                };
            }

            actions.push(
                LevelAction::MoveEvents(
                    drag_ids
                        .iter()
                        .map(|(event_i, event_time)| {
                            let mut time = *event_time + cursor_time - initial_time;
                            if level_editor
                                .level
                                .timing
                                .is_beat_aligned(*event_time)
                                .is_some()
                            {
                                time = level_editor.level.timing.snap_to_best_alignment(time).0;
                            }
                            (*event_i, Change::Set(time))
                        })
                        .collect(),
                )
                .into(),
            );
        }

        // Start selection area drag if Shift clicking
        let dragging = if let Some(drag) = &editor.drag
            && let DragTarget::TimelineEvent { .. } = drag.target
        {
            true
        } else {
            false
        };
        if !dragging
            && context.can_focus()
            && self.state.mouse_left.just_pressed
            && context.mods.shift
        {
            // Add to selection
            let original = level_editor.selection.clone();
            actions.push(EditorStateAction::StartDrag(
                DragTarget::SelectionAreaTimeline { original },
            ));
        }

        // Timing points
        for (idx, point) in level_editor.level.timing.points.iter().enumerate() {
            let idx = TopLevelEventIdx::Timing(idx);
            regular_event(
                idx,
                point.time,
                0,
                atlas.timeline_metronome(),
                &mut extra_selection,
                actions,
                &mut occupied,
                &mut self.dots,
            );
        }

        // Events
        for (event_i, event) in level_editor.level.events.iter().enumerate() {
            let event_idx = EditorEventIdx::Event(event_i);
            let visible = (event.time + pre_event_time(&event.event) + self.scroll).abs()
                < self.visible_scroll() / 2;

            match &event.event {
                Event::Light(light_event) => {
                    let light_id = LightId { event: event_i };
                    // Waypoints view when single light is selected
                    // and not in area selection mode (unless selecting waypoints)
                    let is_light_selected_single = original_selection.is_light_single(light_id);
                    let show_light_waypoints = is_light_selected_single;
                    if show_light_waypoints {
                        let from_time = event.time;
                        let from = render_time(&self.highlight_line, from_time).center();
                        let to_time = event.time + light_event.movement.duration();
                        let to = render_time(&self.highlight_line, to_time).center();

                        let tick_size = vec2(4.0, 16.0) * self.ppu;

                        // Fade in
                        timeline_tick(
                            tick_size,
                            from,
                            atlas.timeline_tick_smol(),
                            actions,
                            &mut |actions, target| {
                                // Drag fade in
                                let fade_in =
                                    event.time + light_event.movement.get_fade_in() - target;
                                actions.push(
                                    LevelAction::ChangeFadeIn(light_id, Change::Set(fade_in))
                                        .into(),
                                );
                            },
                            &mut |actions| {
                                actions.push(
                                    LevelAction::FlushChanges(Some(HistoryLabel::FadeIn(light_id)))
                                        .into(),
                                );
                            },
                        );

                        // Fade out
                        timeline_tick(
                            tick_size,
                            to,
                            atlas.timeline_tick_smol(),
                            actions,
                            &mut |actions, target| {
                                let fade_out =
                                    target - to_time + light_event.movement.get_fade_out();
                                actions.push(
                                    LevelAction::ChangeFadeOut(light_id, Change::Set(fade_out))
                                        .into(),
                                );
                            },
                            &mut |actions| {
                                actions.push(
                                    LevelAction::FlushChanges(Some(HistoryLabel::FadeOut(
                                        light_id,
                                    )))
                                    .into(),
                                );
                            },
                        );

                        // Waypoints
                        let last_id = WaypointId::Frame(
                            light_event.movement.waypoints.len().saturating_sub(1),
                        );
                        for (waypoint_id, _, offset) in light_event.movement.timed_transforms() {
                            let is_waypoint_selected = level_editor
                                .selection
                                .is_waypoint_selected(light_id, waypoint_id);

                            let waypoint_time = event.time + offset;
                            let position = render_light(waypoint_time, 0).center();
                            if !self.state.position.contains(position) {
                                continue;
                            }

                            // Icon
                            let position = Aabb2::point(position).extend_uniform(5.0 * self.ppu);
                            let texture = atlas.timeline_waypoint();
                            // TODO: somehow mask this with other stuff
                            let icon = context
                                .state
                                .get_or(self.state.id, || IconButtonWidget::new(texture));
                            icon.color = if is_waypoint_selected {
                                ThemeColor::Highlight
                            } else {
                                ThemeColor::Light
                            };
                            icon.update(position, context, self.ppu);
                            context.update_focus(icon.state.hovered);
                            selectable(
                                EditorEventIdx::Waypoint(light_id, waypoint_id),
                                &icon.state,
                                &mut extra_selection,
                            );

                            // Tick
                            let position =
                                render_time(&self.highlight_line, event.time + offset).center();
                            let position = Aabb2::point(position).extend_symmetric(tick_size / 2.0);
                            let texture = match waypoint_id {
                                WaypointId::Initial => atlas.timeline_tick_big(),
                                WaypointId::Frame(_) if waypoint_id == last_id => {
                                    atlas.timeline_tick_mid()
                                }
                                WaypointId::Frame(_) => atlas.timeline_tick_smol(),
                                WaypointId::Last => atlas.timeline_tick_mid(),
                            };
                            let tick = context.state.get_or(self.state.id, || {
                                // TODO: somehow mask this with other stuff
                                IconButtonWidget::new(texture)
                                    .highlight(HighlightMode::Color(ThemeColor::Highlight))
                            });
                            tick.update(position, context, self.ppu);
                            context.update_focus(tick.state.hovered);

                            // Waypoint drag
                            let is_dragging = if let Some(drag) = &editor.drag
                                && let DragTarget::TimelineEvent { targets, .. } = &drag.target
                                && targets.iter().any(|(id, _)| {
                                    *id == EditorEventIdx::Waypoint(light_id, waypoint_id)
                                }) {
                                true
                            } else {
                                false
                            };
                            if (icon.state.mouse_left.just_pressed
                                || tick.state.mouse_left.just_pressed)
                                && !multi_select_mode
                                || select_single_thing && icon.state.hovered
                            {
                                if multi_select_mode {
                                    // Toggle selection
                                    actions.push(
                                        LevelAction::SelectWaypoint(
                                            selection_mode,
                                            light_id,
                                            vec![waypoint_id],
                                            false,
                                        )
                                        .into(),
                                    );
                                } else if is_waypoint_selected {
                                    actions.extend([EditorStateAction::StartDrag(
                                        DragTarget::TimelineEvent {
                                            initial_time: waypoint_time,
                                            targets: level_editor
                                                .selection
                                                .to_editor_events()
                                                .into_iter()
                                                .filter_map(|id| {
                                                    Some((id, editor_event_time(id, level_editor)?))
                                                })
                                                .collect(),
                                        },
                                    )]);
                                } else {
                                    let id = EditorEventIdx::Waypoint(light_id, waypoint_id);
                                    actions.extend([
                                        LevelAction::SelectWaypoint(
                                            SelectMode::Set,
                                            light_id,
                                            vec![waypoint_id],
                                            false,
                                        )
                                        .into(),
                                        EditorStateAction::StartDrag(DragTarget::TimelineEvent {
                                            initial_time: waypoint_time,
                                            targets: vec![(id, waypoint_time)],
                                        }),
                                    ]);
                                }
                            } else if !context.cursor.left.down && is_dragging {
                                actions.extend([
                                    LevelAction::FlushChanges(Some(
                                        HistoryLabel::MoveWaypointTime(light_id, waypoint_id),
                                    ))
                                    .into(),
                                    EditorStateAction::EndDrag,
                                ]);
                            }
                        }
                    }

                    let mut is_hovered = false;
                    let mut overlapped = 0;
                    let light_time = event.time + light_event.movement.get_fade_in();
                    // Idle light icon
                    if visible && !show_light_waypoints {
                        let on_top_of_highlight = self.highlight_bar.as_ref().is_some_and(|bar| {
                            (bar.from_time - OVERLAP_MARGIN..=bar.to_time + OVERLAP_MARGIN)
                                .contains(&light_time)
                        });
                        overlapped = *get_occupied(level_editor, &mut occupied, light_time)
                            .and_modify(|x| *x += 1)
                            .or_insert(if on_top_of_highlight { 1 } else { 0 });

                        // Check if there is enough visual space to render the event that high
                        if overlapped as f32 <= self.expansion.current + 0.5 {
                            let light = render_light(light_time, overlapped);
                            let texture = match light_event.shape {
                                Shape::Circle { .. } => atlas.timeline_circle(),
                                Shape::Line { .. } => atlas.timeline_square(),
                                Shape::Rectangle { .. } => atlas.timeline_square(),
                            };
                            // TODO: somehow mask this with other stuff
                            let icon = context
                                .state
                                .get_or(self.state.id, || IconButtonWidget::new(texture.clone()));
                            icon.update(light, context, self.ppu);
                            context.update_focus(icon.state.hovered);
                            selectable(
                                EditorEventIdx::Event(light_id.event),
                                &icon.state,
                                &mut extra_selection,
                            );

                            let is_selected = level_editor.selection.is_light_selected(light_id);
                            icon.color = if light_event.danger {
                                ThemeColor::Danger
                            } else {
                                ThemeColor::Light
                            };
                            if is_selected {
                                icon.bg_color = ThemeColor::Highlight;
                            } else {
                                icon.bg_color = ThemeColor::Dark;
                            }
                            icon.texture = texture;
                            is_hovered = is_hovered || icon.state.hovered;
                            if icon.state.hovered {
                                actions.push(LevelAction::HoverLight(light_id).into());
                            }
                            if icon.state.mouse_left.just_pressed && !multi_select_mode
                                || select_single_thing && icon.state.hovered
                            {
                                if multi_select_mode {
                                    // Toggle selection
                                    actions.push(
                                        LevelAction::SelectLight(selection_mode, vec![light_id])
                                            .into(),
                                    );
                                } else if level_editor.selection.is_light_selected(light_id) {
                                    // Drag whole selection
                                    actions.push(EditorStateAction::StartDrag(
                                        DragTarget::TimelineEvent {
                                            initial_time: light_time,
                                            targets: level_editor
                                                .selection
                                                .to_editor_events()
                                                .into_iter()
                                                .filter_map(|id| {
                                                    Some((id, editor_event_time(id, level_editor)?))
                                                })
                                                .collect(),
                                        },
                                    ));
                                } else {
                                    // Drag single light
                                    actions.extend([
                                        LevelAction::SelectLight(SelectMode::Set, vec![light_id])
                                            .into(),
                                        EditorStateAction::StartDrag(DragTarget::TimelineEvent {
                                            initial_time: light_time,
                                            targets: vec![(event_idx, event.time)],
                                        }),
                                    ]);
                                }
                            }
                        } else {
                            // Dots to indicate there are more lights in that position
                            let dots = render_time(&self.extra_line, light_time);
                            let texture = atlas.timeline_dots();
                            // TODO: somehow mask this with other stuff
                            let icon = context
                                .state
                                .get_or(self.state.id, || IconWidget::new(texture));
                            icon.update(dots, context, self.ppu);
                        }
                    }
                    let is_hovered =
                        is_hovered || level_editor.level_state.hovered_light == Some(light_id);
                    if !show_light_waypoints && is_hovered {
                        // Hover preview waypoints
                        for (_, _, offset) in light_event.movement.timed_transforms() {
                            // Icon
                            let position = render_light(event.time + offset, overlapped).center();
                            if !self.state.position.contains(position) {
                                continue;
                            }

                            let position = Aabb2::point(position).extend_uniform(5.0 * self.ppu);
                            let texture = atlas.timeline_waypoint();
                            // TODO: somehow mask this with other stuff
                            let icon = context
                                .state
                                .get_or(self.state.id, || IconButtonWidget::new(texture));
                            icon.color = ThemeColor::Light;
                            icon.update(position, context, self.ppu);
                            context.update_focus(icon.state.hovered);
                        }
                    }
                    if show_light_waypoints || is_hovered {
                        // Dots
                        let last_dot_time = event.time;
                        let time = event.time + light_event.movement.duration();

                        // TODO: variable timing within this segment
                        let timing = level_editor.level.timing.get_timing(event.time);

                        let resolution = 4.0; // Ticks per beat
                        let step = timing.beat_time / r32(resolution);
                        let dots = ((time_to_seconds(time - last_dot_time) / step).as_f32() + 0.1)
                            .floor() as usize;
                        let overlapped = if show_light_waypoints { 0 } else { overlapped };
                        let dots = (0..=dots)
                            .map(|i| {
                                let time = last_dot_time + seconds_to_time(step * r32(i as f32));
                                render_light(time, overlapped).center()
                            })
                            .filter(|&pos| self.state.position.contains(pos));

                        self.dots.extend(dots);
                    }
                }
                Event::Effect(effect) => {
                    let is_selected = original_selection.is_single(event_idx);
                    let duration = effect.duration();
                    if let Some(duration) = duration
                        && is_selected
                    {
                        // Start time
                        timeline_tick(
                            vec2(4.0, 16.0) * self.ppu,
                            render_time(&self.highlight_line, event.time).center(),
                            atlas.timeline_tick_smol(),
                            actions,
                            &mut |actions, target| {
                                // Drag start time
                                let duration = (duration + event.time - target).max(1);
                                actions.push(
                                    LevelAction::list_with(
                                        HistoryLabel::MoveEvent(event_idx),
                                        [
                                            LevelAction::MoveEvent(event_idx, Change::Set(target)),
                                            LevelAction::ChangeEffectDuration(
                                                event_i,
                                                Change::Set(duration),
                                            ),
                                        ],
                                    )
                                    .into(),
                                );
                            },
                            &mut |actions| {
                                actions.push(
                                    LevelAction::FlushChanges(Some(HistoryLabel::MoveEvent(
                                        event_idx,
                                    )))
                                    .into(),
                                );
                            },
                        );

                        // End time
                        timeline_tick(
                            vec2(4.0, 16.0) * self.ppu,
                            render_time(&self.highlight_line, event.time + duration).center(),
                            atlas.timeline_tick_smol(),
                            actions,
                            &mut |actions, target| {
                                // Drag end time
                                let duration = (target - event.time).max(1);
                                actions.push(
                                    LevelAction::ChangeEffectDuration(
                                        event_i,
                                        Change::Set(duration),
                                    )
                                    .into(),
                                );
                            },
                            &mut |actions| {
                                actions.push(
                                    LevelAction::FlushChanges(Some(HistoryLabel::EventDuration(
                                        event_i,
                                    )))
                                    .into(),
                                );
                            },
                        );
                    }

                    if visible {
                        let texture = match effect {
                            EffectEvent::PaletteSwap(_) => atlas.timeline_palette_swap(),
                            EffectEvent::RgbSplit(_) => atlas.timeline_rgb_split(),
                            EffectEvent::CameraShake(..) => atlas.timeline_shake(),
                            EffectEvent::Saturation(..) => atlas.timeline_saturation(),
                            EffectEvent::Vignette(..) => atlas.timeline_vignette(),
                            EffectEvent::ScreenCurvature(..) => atlas.timeline_curvature(),
                            EffectEvent::NoiseOffset(..) => atlas.timeline_noise(),
                            EffectEvent::Spotlight(..) => atlas.mod_spotlight(),
                            EffectEvent::Camera(..) => atlas.timeline_camera(),
                        };

                        regular_event(
                            TopLevelEventIdx::Event(event_i),
                            event.time,
                            duration.unwrap_or(0),
                            texture,
                            &mut extra_selection,
                            actions,
                            &mut occupied,
                            &mut self.dots,
                        );
                    }
                }
            }
        }

        // Update selection area
        if let Some(drag) = &editor.drag
            && let DragTarget::SelectionAreaTimeline { original } = &drag.target
            && drag.moved
        {
            let mut selection = original.clone();
            // TODO: proper selection modes
            if context.mods.shift {
                selection.merge(extra_selection)
            } else if !extra_selection.is_empty() {
                // If the selection is empty - ignore
                selection = extra_selection
            }
            actions.push(LevelAction::SetSelection(selection).into());
        }

        let dragging = if let Some(drag) = &editor.drag
            && let DragTarget::TimelineEvent { .. } = drag.target
        {
            true
        } else {
            false
        };
        // NOTE: overlapping events
        // Normally, events stack on top of each other on the timeline.
        // However, when one light is selected, the timeline view squishes down
        // so it is easier to edit the waypoints of that light.
        // Unless SHIFT is pressed, in which case we're in *multi-select mode*:
        // timeline view grows to fit all lights allowing us to select them.
        self.expansion.target = if self.state.hovered
            && (self.highlight_bar.is_none() || multi_select_mode || dragging)
        {
            occupied.into_values().max().unwrap_or(0) as f32
        } else {
            0.0
        };
        if dragging {
            // Limit expansion dropping which could prevent the dragging from finishing
            self.expansion.target = self.expansion.target.max(self.expansion.current);
        }

        // Start selection area drag
        if !dragging && context.can_focus() && self.state.mouse_left.just_pressed {
            let original = if context.mods.shift {
                // Add to selection
                level_editor.selection.clone()
            } else if let Some(light_id) = level_editor.selection.light_single() {
                // Select waypoints
                Selection::Lights(vec![light_id])
            } else {
                // New selection
                Selection::Empty
            };
            actions.push(EditorStateAction::StartDrag(
                DragTarget::SelectionAreaTimeline { original },
            ));
        }

        // Main line ticks
        self.ticks.clear();
        let points = &level_editor.level.timing.points;
        for (timing, next) in points
            .iter()
            .zip(points.iter().skip(1).map(Some).chain([None]))
        {
            let from = timing.time;
            let until = next.map(|timing| timing.time);
            for i in 0i32.. {
                let offset = r32(i as f32) * timing.beat_time;
                let time = from + seconds_to_time(offset);

                let mut check_time = -(time + self.scroll);
                if time < -self.scroll {
                    // NOTE: technically imprecise calculation of the next beat timing
                    // but this is strictly for visualization so it doesn't matter much
                    check_time -= seconds_to_time(timing.beat_time);
                }
                if check_time > self.visible_scroll() / 2 {
                    continue;
                }

                let mut tick = |offset: BeatTime, subdivision: i64| {
                    let offset = (r32(i as f32) + offset.as_beats()) * timing.beat_time;
                    let time = from + seconds_to_time(offset);
                    if until.is_none_or(|limit| time < limit) {
                        self.ticks
                            .push((render_time(&self.main_line, time).center(), subdivision));
                    }
                };

                let ticks_per_beat = BeatTime::WHOLE.units() / beat_snap.units();
                for i in 1..ticks_per_beat {
                    let ratio = Ratio::new(beat_snap.units() * i, BeatTime::WHOLE.units());
                    tick(beat_snap * i, *ratio.denom());
                }
                // tick(BeatTime::HALF, 2);
                // tick(BeatTime::QUARTER, 4);
                // tick(BeatTime::QUARTER * 3, 4);

                if until.is_some_and(|limit| time >= limit)
                    || time + self.scroll > self.visible_scroll() / 2
                {
                    break;
                }

                self.ticks
                    .push((render_time(&self.main_line, time).center(), 1));
            }
        }
        // Sort by descending subdivision: whole beats first, then half, quarter, etc.
        self.ticks.sort_by_key(|(_, subdivision)| -*subdivision);

        // Time marks
        self.marks.clear();
        if let Some(level) = &level_editor.level_state.dynamic_level {
            let pos = render_time(&self.main_line, level.time()).center();
            if self.state.position.contains(pos) {
                self.marks
                    .push((pos, Color::lerp(theme.dark, theme.light, 0.5)));
            }
        }
        if let Some(level) = &level_editor.level_state.static_level {
            let pos = render_time(&self.main_line, level.time()).center();
            if self.state.position.contains(pos) {
                self.marks.push((pos, theme.light));
            }
        }

        *context.can_focus.borrow_mut() = focus;
    }

    pub fn get_cursor_time(&self) -> Time {
        self.get_time_at(self.cursor_pos.x)
    }

    fn get_time_at(&self, pos: f32) -> Time {
        ((pos - self.state.position.center().x) / self.scale) as Time - self.scroll
    }

    pub fn update(
        &mut self,
        position: Aabb2<f32>,
        context: &UiContext,
        editor: &Editor,
        level_editor: &LevelEditor,
        actions: &mut Vec<EditorStateAction>,
    ) {
        self.cursor_pos = context.cursor.position;
        self.expansion.update(context.delta_time);

        let layout_pixel_size = position.height() / 19.0;
        self.ppu = (ctl_render_core::get_pixel_scale(context.screen.size().map(|x| x as usize))
            * 0.5)
            .ceil()
            .max(0.5);
        // {
        //     // Try aligning better to pixels if doesnt change size too much
        //     let mut quart = self.ppu * 4.0;
        //     if quart.fract() <= 0.1 || quart.fract() >= 0.9 {
        //         quart = quart.round();
        //     }
        //     self.ppu = quart / 4.0;
        // }

        let allocated_position = position;
        let panel_width = 5.0 * context.layout_size;

        // Expand the timeline view up
        let expansion = self.expansion.current * self.ppu * (LIGHT_LINE_WIDTH + LIGHT_LINE_SPACE);
        let mut position = position
            .extend_up(expansion)
            .extend_symmetric(vec2(-panel_width, 0.0));
        let state_top = position.max.y;

        let ceiling = position.cut_top(layout_pixel_size * 3.0);
        self.ceiling.update(ceiling, context);

        let extra = position.cut_top(layout_pixel_size * 3.0);
        self.extra_line.update(extra, context);
        position.cut_top(layout_pixel_size * 2.0);

        let lights = position.cut_top(layout_pixel_size * LIGHT_LINE_WIDTH + expansion);
        self.lights_line.update(lights, context);
        position.cut_top(layout_pixel_size * 4.0);

        let main = position.cut_top(layout_pixel_size * 16.0);
        self.main_line.update(main, context);
        position.cut_top(layout_pixel_size * 4.0);

        let highlight = position.cut_top(layout_pixel_size * 16.0);
        self.highlight_line.update(highlight, context);

        let scroll_speed = editor
            .config
            .timeline
            .get_scroll_speed(context.mods.shift, context.mods.alt);

        // Calculate allocated state for side panels
        let mut allocated_position =
            allocated_position.with_height(allocated_position.max.y - position.max.y, 1.0);
        self.allocated_position.update(allocated_position, context);

        // Cut panels on the sides for extra info
        let mut left_panel = allocated_position.cut_left(panel_width);
        let right_panel = allocated_position.cut_right(panel_width);

        {
            // Left panel - Current time
            let _l = context.state.start_layer();

            self.left_panel.update(left_panel, context);

            let mut current_time = left_panel.split_top(0.5);
            current_time.cut_left(current_time.width() * 0.1);
            let time = context.state.get_or(self.state.id, || {
                TextWidget::new("Time: XX:XX.XXX").aligned(vec2(0.0, 0.5))
            });

            let focus_time = editor.drag.as_ref().and_then(|drag| {
                if let DragTarget::TimelineEvent { targets, .. } = &drag.target
                    && targets.len() == 1
                    && let Some(&(id, _)) = targets.first()
                {
                    match id {
                        EditorEventIdx::Event(i) => level_editor
                            .level
                            .events
                            .get(i)
                            .map(|event| event.time + pre_event_time(&event.event)),
                        EditorEventIdx::Waypoint(light_id, waypoint_id) => level_editor
                            .level
                            .events
                            .get(light_id.event)
                            .and_then(|event| {
                                if let Event::Light(light) = &event.event
                                    && let Some(waypoint_time) =
                                        light.movement.get_time(waypoint_id)
                                {
                                    Some(event.time + waypoint_time)
                                } else {
                                    None
                                }
                            }),
                        EditorEventIdx::Timing(i) => level_editor
                            .level
                            .timing
                            .points
                            .get(i)
                            .map(|point| point.time),
                    }
                } else {
                    None
                }
            });
            let color = if focus_time.is_some() {
                context.theme().highlight
            } else {
                context.theme().light
            };

            let display_time =
                ctl_util::display_time(focus_time.unwrap_or(self.raw_current_time), true);
            time.text = format!("Time: {}", display_time).into();
            time.update(current_time, context);
            time.options.size = current_time.height() * 0.4;
            time.options.color = color;

            // Current beat
            let mut current_beat = left_panel;
            current_beat.cut_left(current_beat.width() * 0.1);
            let beat = context.state.get_or(self.state.id, || {
                TextWidget::new("Beat: XX X/X").aligned(vec2(0.0, 1.0))
            });

            let beat_time = focus_time.unwrap_or(self.raw_target_time);
            let beat_time = level_editor.level.timing.get_relative_beat_time(beat_time);
            let ratio = Ratio::new(beat_time.units(), BeatTime::UNITS_PER_BEAT);
            let sub_division = *ratio.denom();
            let mut sub_beat = *ratio.numer();
            let beat_whole = sub_beat / sub_division;
            sub_beat -= beat_whole * sub_division;

            beat.text = if sub_beat > 0 {
                format!("Beat: {}  {}/{}", beat_whole + 1, sub_beat, sub_division).into()
            } else {
                format!("Beat: {}", beat_whole + 1).into()
            };
            beat.update(current_beat, context);
            beat.options.size = current_beat.height() * 0.35;
            beat.options.color = color;
        }

        {
            // Right panel - Timing subdivision
            let _l = context.state.start_layer();

            let allowed_subdivisions = [1, 2, 3, 4, 6, 8, 12, 16];
            let current_subdivision = BeatTime::WHOLE.units() / level_editor.beat_snap.units();
            let current_i = allowed_subdivisions
                .iter()
                .position(|d| *d == current_subdivision)
                .unwrap_or(0);
            let mut new_i = current_i;

            let mut panel = right_panel;
            self.right_panel.update(panel, context);

            let text_pos = panel.split_top(0.5);
            let text = context.state.get_or(self.state.id, || {
                TextWidget::new("1 / X").aligned(vec2(0.5, 0.0))
            });
            text.update(text_pos, context);
            text.text = format!("1 / {}", current_subdivision).into();

            let button_left = panel.split_left(0.5);
            let button = context.state.get_or(self.state.id, || {
                IconButtonWidget::new(context.context.assets.atlas.button_prev())
            });
            button.update(button_left, context, self.ppu);
            if button.state.mouse_left.clicked {
                new_i = new_i
                    .checked_sub(1)
                    .unwrap_or(allowed_subdivisions.len() - 1);
            }

            let button = context.state.get_or(self.state.id, || {
                IconButtonWidget::new(context.context.assets.atlas.button_next())
            });
            button.update(panel, context, self.ppu);
            if button.state.mouse_left.clicked {
                new_i += 1;
                if new_i >= allowed_subdivisions.len() {
                    new_i = 0;
                }
            }

            if current_i != new_i
                && let Some(&subdivision) = allowed_subdivisions.get(new_i)
            {
                actions.push(
                    LevelAction::SetBeatSnap(BeatTime::from_units(
                        BeatTime::WHOLE.units() / subdivision,
                    ))
                    .into(),
                );
            }
        }

        // Update state
        let state_full = Aabb2 {
            min: vec2(position.min.x, position.max.y),
            max: vec2(position.max.x, state_top),
        };
        self.state.update(state_full, context);
        if self.state.hovered {
            let delta = context.cursor.scroll_dir();
            if delta != 0 {
                if context.mods.ctrl {
                    // Zoom on the timeline
                    let delta = delta as f32;
                    actions.push(LevelAction::TimelineZoom(Change::Add(delta)).into());
                } else {
                    // Scroll on the timeline
                    actions.push(EditorAction::ScrollTimeBy(scroll_speed, delta).into());
                }
            }
        }
        if self.state.mouse_right.clicked {
            // TODO: maybe more specific to actual timeline actions
            actions.push(LevelAction::Cancel.into());
        }

        if self.main_line.mouse_left.clicked {
            let time = self.get_cursor_time();
            actions.push(LevelAction::ScrollTime(Change::Set(time)).into());
        }

        self.reload(context, editor, level_editor, actions);

        context.update_focus(self.state.hovered); // Take focus
    }
}

/// The time at the start of the event that exists but is not visualized.
fn pre_event_time(event: &Event) -> Time {
    match event {
        Event::Light(light) => light.movement.get_fade_in(),
        _ => 0,
    }
}

impl Widget for TimelineWidget {
    simple_widget_state!();
    fn draw_top(&self, context: &UiContext, geometry: &mut Geometry) {
        let pixel = self.ppu;
        let theme = context.theme();
        let atlas = &context.context.assets.atlas;

        let mut window = Geometry::new();

        // Selection
        if let Some(area) = self.selection_area {
            context
                .geometry
                .quad_outline(area, pixel, theme.light, &mut window);
            // self.ui.fill_quad(
            //     selection.extend_uniform(width),
            //     crate::util::with_alpha(color, 0.5),
            //     &mut ui_buffer,
            // );
            // self.ui
            //     .draw_outline(selection, width, color, &mut ui_buffer);
        }

        // Current arrow
        {
            let texture = &atlas.timeline_current_arrow();
            let size = (texture.size().as_f32() * pixel).map(|x| x.round() as usize);
            let position = geng_utils::pixel::pixel_perfect_aabb(
                self.ceiling.position.align_pos(vec2(0.5, 1.0)),
                vec2(0.5, 1.0),
                size,
                &geng::PixelPerfectCamera,
                context.geometry.framebuffer_size.as_f32(),
            );

            context.geometry.texture(
                position,
                mat3::identity(),
                theme.highlight,
                texture,
                &mut window,
            );
        }

        // Main line ticks
        for &(pos, subdivision) in &self.ticks {
            let white = theme.light;
            let red = theme.danger;
            let cyan = theme.highlight;
            let mut yellow =
                Color::from_vec4(Color::WHITE.to_vec4() - cyan.to_vec4()).map_rgb(|x| x.max(0.0));
            yellow.a = 1.0;
            let (color, texture) = match subdivision {
                1 => (white, &atlas.timeline_tick_big()),
                2 => (red, &atlas.timeline_tick_mid()),
                3 => (yellow, &atlas.timeline_tick_mid()),
                4 => (cyan, &atlas.timeline_tick_smol()),
                6 => (Color::lerp(yellow, red, 0.5), &atlas.timeline_tick_smol()),
                8 => (Color::lerp(yellow, cyan, 0.25), &atlas.timeline_tick_tiny()),
                12 => (Color::lerp(yellow, red, 0.8), &atlas.timeline_tick_tiny()),
                16 => (Color::lerp(cyan, red, 0.5), &atlas.timeline_tick_tiny()),
                _ => {
                    // Unknown beat separation
                    (red, &atlas.timeline_tick_smol())
                }
            };
            context
                .geometry
                .texture_pp_at(pos, color, pixel, texture, &mut window);
        }

        let position = self.state.position;
        context.geometry.masked(position, window, geometry);
        let width = pixel * 2.0;
        context
            .geometry
            .quad_outline(position.extend_uniform(width), width, theme.light, geometry);
    }
    fn draw(&self, context: &UiContext, geometry: &mut Geometry) {
        let pixel = self.ppu;
        let theme = context.theme();
        let atlas = &context.context.assets.atlas;
        let bounds = self.state.position;

        // Lifetime dots
        for &dot in &self.dots {
            let dot = geng_utils::pixel::pixel_perfect_aabb(
                dot,
                vec2(0.5, 0.5),
                vec2::splat(pixel * 2.0).map(|x| x.round() as usize),
                &geng::PixelPerfectCamera,
                context.geometry.framebuffer_size.as_f32(),
            );
            context.geometry.quad(dot, theme.light, geometry);
        }

        // Main
        let main_bar = self.main_line.position;
        let mut main_bar = main_bar.align_aabb(vec2(main_bar.width(), pixel * 4.0), vec2(0.5, 0.5));
        main_bar.min = main_bar
            .min
            .clamp_coordinates(bounds.min.x..=bounds.max.x, bounds.min.y..=bounds.max.y);
        main_bar.max = main_bar
            .max
            .clamp_coordinates(bounds.min.x..=bounds.max.x, bounds.min.y..=bounds.max.y);
        context.geometry.quad(main_bar, theme.light, geometry);

        // Highlight
        if let Some(bar) = &self.highlight_bar {
            let highlight_bar = Aabb2::from_corners(bar.from, bar.to);
            let mut highlight_bar =
                highlight_bar.align_aabb(vec2(highlight_bar.width(), pixel * 4.0), vec2(0.5, 0.5));
            highlight_bar.min = highlight_bar
                .min
                .clamp_coordinates(bounds.min.x..=bounds.max.x, bounds.min.y..=bounds.max.y);
            highlight_bar.max = highlight_bar
                .max
                .clamp_coordinates(bounds.min.x..=bounds.max.x, bounds.min.y..=bounds.max.y);
            context
                .geometry
                .quad(highlight_bar, theme.highlight, geometry);
        }

        // Time marks
        for &(pos, color) in &self.marks {
            let texture = atlas.timeline_time_mark();
            context
                .geometry
                .texture_pp_at(pos, color, pixel, &texture, geometry);
        }

        let waveform = &self.music_waveform;
        if !waveform.is_empty() {
            // Music waveform - find the visible range
            let (from, to) = self.visible_range();
            // TODO: figure out why the rendering is not exact to the widget size
            let from = from + 50;
            let to = to + 25;

            let music_duration = self
                .cached_music
                .as_ref()
                .map_or(0.0, |music| music.sound.duration().as_secs_f64());
            let from = time_to_seconds(from.max(0)).as_f32() as f64 / music_duration.max(1.0);
            let to = time_to_seconds(to.max(0)).as_f32() as f64 / music_duration.max(1.0);
            // NOTE: rounding to divisible by 9 to ensure the triangular vertex count
            // Specifically 9 because there are 3 triangles per waveform bar.
            let from =
                ((from * waveform.len() as f64) as usize).clamp(0, waveform.len() - 1) / 9 * 9;
            let to = ((to * waveform.len() as f64) as usize).clamp(0, waveform.len() - 1) / 9 * 9;
            let music_offset = self.music_offset;

            if from < to {
                // render at the scale of the timeline
                let waveform = &waveform[from..to];
                let triangles: Vec<_> = waveform
                    .iter()
                    .map(|&pos| {
                        let pos =
                            pos * vec2(
                                self.scale * TIME_IN_FLOAT_TIME as f32,
                                self.allocated_position.position.height() * 0.5,
                            ) + self.main_line.position.center()
                                + vec2((self.scroll - music_offset) as f32 * self.scale, 0.0);
                        ctl_ui::geometry::GeometryTriangleVertex {
                            a_z: 0.0,
                            a_pos: pos,
                            a_color: ctl_util::with_alpha(theme.light, 0.5),
                            a_vt: vec2::ZERO,
                        }
                    })
                    .collect();
                context.geometry.custom(triangles, geometry);
            }
        }

        // NOTE: mask is done manually because it weirdly affects the rendering order
        let width = pixel * 2.0;

        context
            .geometry
            .quad_fill(bounds.extend_uniform(width), width, theme.dark, geometry);

        // Side panels
        // {
        //     let _l = context.geometry.override_z_index(1);
        //     context
        //         .geometry
        //         .quad_fill(self.left_panel.position, width, theme.dark, geometry);
        //     context
        //         .geometry
        //         .quad_fill(self.right_panel.position, width, theme.dark, geometry);
        // }

        context.geometry.quad_outline(
            self.allocated_position.position.extend_uniform(width),
            width,
            theme.light,
            geometry,
        );
    }
}

#[derive(Clone)]
struct IconWidget {
    state: WidgetState,
    texture: SubTexture,
    color: ThemeColor,
    ppu: f32,
}

impl IconWidget {
    pub fn new(texture: SubTexture) -> Self {
        Self {
            state: WidgetState::new(),
            texture,
            color: ThemeColor::Light,
            ppu: 1.0,
        }
    }
    pub fn update(&mut self, position: Aabb2<f32>, context: &UiContext, ppu: f32) {
        self.ppu = ppu;
        self.state.update(position, context);
    }
}

impl Widget for IconWidget {
    simple_widget_state!();
    fn draw(&self, context: &UiContext, geometry: &mut Geometry) {
        let pixel_scale = self.ppu;
        let theme = context.theme();

        let fg_color = theme.get_color(self.color);

        context.geometry.texture_pp_at(
            self.state.position.center(),
            fg_color,
            pixel_scale,
            &self.texture,
            geometry,
        );
    }
}

#[derive(Debug, Clone, Copy)]
enum HighlightMode {
    SwapColors,
    Color(ThemeColor),
}

#[derive(Clone)]
struct IconButtonWidget {
    state: WidgetState,
    texture: SubTexture,
    color: ThemeColor,
    bg_color: ThemeColor,
    highlight: HighlightMode,
    ppu: f32,
}

impl IconButtonWidget {
    pub fn new(texture: SubTexture) -> Self {
        Self {
            state: WidgetState::new(),
            texture,
            color: ThemeColor::Light,
            bg_color: ThemeColor::Dark,
            highlight: HighlightMode::SwapColors,
            ppu: 1.0,
        }
    }

    pub fn highlight(mut self, mode: HighlightMode) -> Self {
        self.highlight = mode;
        self
    }

    pub fn update(&mut self, position: Aabb2<f32>, context: &UiContext, ppu: f32) {
        self.ppu = ppu;
        self.state.update(position, context);
        context.update_focus(self.state.hovered);
    }
}

impl Widget for IconButtonWidget {
    simple_widget_state!();
    fn draw(&self, context: &UiContext, geometry: &mut Geometry) {
        let pixel_scale = self.ppu;
        let theme = context.theme();
        let outline_width = pixel_scale * 3.0;

        let mut fg_color = theme.get_color(self.color);
        let mut bg_color = theme.get_color(self.bg_color);

        match self.highlight {
            HighlightMode::SwapColors => {
                if self.state.hovered {
                    std::mem::swap(&mut fg_color, &mut bg_color);
                }

                let size = (self.texture.size().as_f32() * pixel_scale).map(|x| x.round() as usize);
                let position = ctl_util::pixel_perfect_aabb_direct(
                    self.state.position.center(),
                    vec2(0.5, 0.5),
                    size.as_f32(),
                );

                context.geometry.texture(
                    position,
                    mat3::identity(),
                    fg_color,
                    &self.texture,
                    geometry,
                );
                context.geometry.quad_fill(
                    position.extend_uniform(outline_width + pixel_scale),
                    outline_width,
                    bg_color,
                    geometry,
                );
            }
            HighlightMode::Color(highlight) => {
                if self.state.hovered {
                    fg_color = theme.get_color(highlight);
                }
                context.geometry.texture_pp_at(
                    self.state.position.center(),
                    fg_color,
                    pixel_scale,
                    &self.texture,
                    geometry,
                );
            }
        }
    }
}

fn editor_event_time(id: EditorEventIdx, level_editor: &LevelEditor) -> Option<Time> {
    match id {
        EditorEventIdx::Event(idx) => {
            let event = level_editor.level.events.get(idx)?;
            Some(event.time)
        }
        EditorEventIdx::Waypoint(light_id, waypoint_id) => {
            let event = level_editor.level.events.get(light_id.event)?;
            if let Event::Light(light) = &event.event {
                let time = light.movement.get_time(waypoint_id)?;
                Some(event.time + time)
            } else {
                None
            }
        }
        EditorEventIdx::Timing(idx) => Some(level_editor.level.timing.points.get(idx)?.time),
    }
}

fn build_waveform(sound: &[f32], sample_rate: f32) -> Vec<vec2<f32>> {
    let mut triangles = Vec::new();

    let mut prev_amp = 0.0;
    let mut prev_x = 0.0;
    const CHUNK_SIZE: usize = 400;
    let (chunks, _) = sound.as_chunks::<CHUNK_SIZE>();
    for (i, chunk) in chunks.iter().enumerate() {
        let amp: f32 = chunk.iter().map(|&amp| amp.abs() / CHUNK_SIZE as f32).sum();
        let amp = amp.sqrt().min(1.0);
        let x = i as f32 / sample_rate * CHUNK_SIZE as f32; // Time in seconds
        triangles.extend([
            // top left
            vec2(prev_x, 0.0),
            vec2(x, amp),
            vec2(prev_x, prev_amp),
            // mid
            vec2(prev_x, 0.0),
            vec2(x, -amp),
            vec2(x, amp),
            // bottom left
            vec2(prev_x, 0.0),
            vec2(prev_x, -prev_amp),
            vec2(x, -amp),
        ]);
        prev_amp = amp;
        prev_x = x;
    }

    triangles
}
