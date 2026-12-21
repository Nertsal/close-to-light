use super::*;

impl EditorState {
    // NOTE: `&mut self` to use the cache
    pub fn process_event(&mut self, event: geng::Event) -> Vec<EditorStateAction> {
        let mut actions = vec![];

        let window = self.context.geng.window();
        let ctrl = window.is_key_pressed(geng::Key::ControlLeft);
        let shift = window.is_key_pressed(geng::Key::ShiftLeft);
        let alt = window.is_key_pressed(geng::Key::AltLeft);

        if self.ui_context.handle_event(&event) {
            return actions;
        }
        match &event {
            geng::Event::KeyPress { key } => {
                if let geng::Key::S = key
                    && ctrl
                {
                    actions.push(EditorAction::Save.into());
                }
            }
            geng::Event::CursorMove { position } => {
                actions.push(EditorStateAction::CursorMove(position.as_f32()));
            }
            geng::Event::Wheel { delta } => {
                actions.push(EditorStateAction::WheelScroll(*delta as f32));
            }
            _ => (),
        }

        if self.ui_focused
            && let geng::Event::Wheel { .. } | geng::Event::MousePress { .. } = &event
        {
            return actions;
        }

        if self.editor.tab != EditorTab::Edit {
            return actions;
        }
        let Some(level_editor) = &self.editor.level_edit else {
            return actions;
        };

        let scroll_speed = self.editor.config.timeline.get_scroll_speed(shift, alt);

        let rotate_by = Angle::from_degrees(r32(15.0));

        match event {
            geng::Event::KeyPress { key } => match key {
                geng::Key::ArrowLeft => {
                    actions.push(EditorAction::ScrollTimeBy(scroll_speed, -1).into());
                }
                geng::Key::ArrowRight => {
                    actions.push(EditorAction::ScrollTimeBy(scroll_speed, 1).into());
                }
                geng::Key::PageDown => {
                    actions.push(EditorAction::ScrollTimeBy(ScrollSpeed::Fast, -1).into());
                }
                geng::Key::PageUp => {
                    actions.push(EditorAction::ScrollTimeBy(ScrollSpeed::Fast, 1).into());
                }
                geng::Key::Home => {
                    actions.push(LevelAction::ScrollTime(Change::Set(Time::ZERO)).into());
                }
                geng::Key::End => {
                    let last_time = level_editor.level.last_time();
                    actions.push(LevelAction::ScrollTime(Change::Set(last_time)).into());
                }

                geng::Key::C if ctrl => {
                    actions.push(LevelAction::Copy.into());
                }
                geng::Key::V if ctrl => {
                    actions.push(LevelAction::Paste.into());
                }
                geng::Key::V if shift => {
                    if let Some((ids, anchor)) = self.get_anchor() {
                        actions.push(
                            LevelAction::list(
                                ids.iter()
                                    .copied()
                                    .map(|id| LevelAction::FlipVertical(id, anchor)),
                            )
                            .into(),
                        );
                    }
                }
                geng::Key::H if shift => {
                    if let Some((ids, anchor)) = self.get_anchor() {
                        actions.push(
                            LevelAction::list(
                                ids.iter()
                                    .copied()
                                    .map(|id| LevelAction::FlipHorizontal(id, anchor)),
                            )
                            .into(),
                        );
                    }
                }
                geng::Key::F => {
                    actions.push(EditorAction::ToggleDynamicVisual.into());
                }
                geng::Key::X => {
                    if let Some(level_editor) = &self.editor.level_edit {
                        // Delete selection
                        match &level_editor.selection {
                            Selection::Empty => {}
                            Selection::Lights(lights) => {
                                let mut lights = lights.clone();
                                // NOTE: delete events in reverse order because we are using raw indexes
                                lights.sort();
                                actions.push(
                                    LevelAction::list(
                                        lights.into_iter().rev().map(LevelAction::DeleteLight),
                                    )
                                    .into(),
                                );
                            }
                            Selection::Waypoints(light_id, waypoints) => {
                                let mut waypoints = waypoints.clone();
                                // NOTE: delete events in reverse order because we are using raw indexes
                                waypoints.sort();
                                actions.push(
                                    LevelAction::list(
                                        waypoints
                                            .into_iter()
                                            .rev()
                                            .map(|id| LevelAction::DeleteWaypoint(*light_id, id)),
                                    )
                                    .into(),
                                );
                            }
                            Selection::Events(_) => {
                                let mut events = level_editor.selection.to_editor_events();
                                // NOTE: delete events in reverse order because we are using raw indexes
                                events.sort();
                                actions.push(
                                    LevelAction::list(
                                        events.into_iter().rev().map(LevelAction::DeleteEvent),
                                    )
                                    .into(),
                                );
                            }
                        }
                    }
                }
                geng::Key::Q => self.rotate(&mut actions, rotate_by),
                geng::Key::E => self.rotate(&mut actions, -rotate_by),
                geng::Key::Z if ctrl => {
                    if shift {
                        actions.push(LevelAction::Redo.into());
                    } else {
                        actions.push(LevelAction::Undo.into());
                    }
                }
                geng::Key::H => {
                    actions.push(EditorAction::ToggleUI.into());
                }
                geng::Key::D => {
                    if let Some(level_editor) = &self.editor.level_edit {
                        if let EditingState::Place { .. } = level_editor.state {
                            actions.push(LevelAction::ToggleDangerPlacement.into());
                        } else if let Selection::Lights(lights) = &level_editor.selection {
                            actions.push(
                                LevelAction::list(
                                    lights.iter().copied().map(LevelAction::ToggleDanger),
                                )
                                .into(),
                            );
                        }
                    }
                }
                geng::Key::W => {
                    actions.push(LevelAction::ToggleWaypointsView.into());
                }
                geng::Key::Backquote => {
                    if ctrl {
                        actions.push(EditorAction::ToggleGrid.into());
                    } else {
                        actions.push(EditorAction::ToggleGridSnap.into());
                    }
                }
                geng::Key::Escape => {
                    actions.push(EditorStateAction::Cancel);
                }
                geng::Key::Space => {
                    if let EditingState::Playing { .. } = &level_editor.state {
                        actions.push(EditorAction::StopPlaying.into());
                    } else {
                        actions.push(EditorAction::StartPlaying.into());
                    }
                }
                geng::Key::Digit1 => actions.extend(self.handle_digit(1)),
                geng::Key::Digit2 => actions.extend(self.handle_digit(2)),
                geng::Key::Digit3 => actions.extend(self.handle_digit(3)),
                geng::Key::Digit4 => actions.extend(self.handle_digit(4)),
                geng::Key::Digit5 => actions.extend(self.handle_digit(5)),
                geng::Key::Digit6 => actions.extend(self.handle_digit(6)),
                geng::Key::Digit7 => actions.extend(self.handle_digit(7)),
                geng::Key::Digit8 => actions.extend(self.handle_digit(8)),
                geng::Key::Digit9 => actions.extend(self.handle_digit(9)),
                geng::Key::Digit0 => actions.extend(self.handle_digit(0)),
                geng::Key::F1 => {
                    actions.push(EditorAction::ToggleUI.into());
                }
                geng::Key::F5 => {
                    actions.push(EditorStateAction::StartPlaytest);
                }
                geng::Key::F11 => window.toggle_fullscreen(),
                _ => {}
            },
            geng::Event::Wheel { delta } => {
                const WHEEL_DISCRETISATION: f32 = 20.0;
                let delta = delta as f32 / WHEEL_DISCRETISATION;
                self.wheel_scroll += delta;
                let delta = self.wheel_scroll - self.wheel_scroll.fract();
                self.wheel_scroll = self.wheel_scroll.fract();
                if delta.abs() > 0.0 && !self.ui_focused && self.ui.game.hovered {
                    if ctrl {
                        // Zoom view in/out
                        let delta = delta.signum() * 0.25;
                        actions.push(EditorAction::SetViewZoom(Change::Add(delta)).into());
                    } else {
                        let mut scale = false;
                        if shift {
                            // Scale light or waypoint
                            let delta = r32(delta.signum() * 0.25);
                            if let EditingState::Waypoints {
                                state: WaypointsState::New,
                                ..
                            } = level_editor.state
                            {
                                // Waypoint placement
                                actions
                                    .push(LevelAction::ScalePlacement(Change::Add(delta)).into());
                                scale = true;
                            } else if let Some((light_id, waypoint_id)) =
                                level_editor.selection.waypoint_single()
                            {
                                // Selected waypoint
                                actions.push(
                                    LevelAction::ScaleWaypoint(
                                        light_id,
                                        waypoint_id,
                                        Change::Add(delta),
                                    )
                                    .into(),
                                );
                                scale = true;
                            } else if let EditingState::Place { .. } = level_editor.state {
                                // Light placement
                                actions
                                    .push(LevelAction::ScalePlacement(Change::Add(delta)).into());
                                scale = true;
                            }
                        }
                        if !scale {
                            // Scroll time
                            let scroll = delta.signum() as i64;
                            actions.push(EditorAction::ScrollTimeBy(scroll_speed, scroll).into());
                        }
                    }
                }
            }
            geng::Event::MousePress { button } => {
                actions.extend(self.cursor_down(button));
            }
            geng::Event::MouseRelease { button } => {
                actions.extend(self.cursor_up(button));
            }
            _ => {}
        }
        actions
    }

    fn handle_digit(&self, digit: u8) -> Vec<EditorStateAction> {
        let mut actions = vec![];

        let Some(level_editor) = &self.editor.level_edit else {
            return actions;
        };

        match &level_editor.state {
            EditingState::Idle | EditingState::Place { .. } => {
                if let Some(&shape) = self
                    .editor
                    .config
                    .shapes
                    .get((digit as usize).saturating_sub(1))
                {
                    actions.push(LevelAction::Shape(shape).into());
                }
            }
            EditingState::Waypoints { .. } => {
                // TODO: better key
                actions.push(LevelAction::NewWaypoint.into());
            }
            _ => (),
        }
        actions
    }

    fn cursor_down(&self, button: geng::MouseButton) -> Vec<EditorStateAction> {
        if self.ui.context_menu.is_open() {
            return vec![EditorStateAction::CloseContextMenu];
        }

        let mut actions = Vec::new();

        if self
            .ui
            .game
            .position
            .contains(self.ui_context.cursor.position)
            || self.editor.render_options.hide_ui
        {
            actions.extend(self.game_cursor_down(button));
        }

        actions
    }

    fn cursor_up(&self, _button: geng::MouseButton) -> Vec<EditorStateAction> {
        vec![EditorStateAction::EndDrag]
    }

    pub(super) fn update_drag(&mut self) -> Vec<EditorStateAction> {
        let mut actions = vec![];

        let Some(level_editor) = &self.editor.level_edit else {
            return actions;
        };

        let Some(drag) = &mut self.editor.drag else {
            return actions;
        };

        match &mut drag.target {
            DragTarget::SelectionArea { original, extra } => {
                let camera = &level_editor.model.camera;
                let from_world = camera
                    .screen_to_world(self.framebuffer_size.as_f32(), drag.from_screen)
                    .as_r32();
                let area = {
                    let a = from_world;
                    let b = self.editor.cursor_world_pos;
                    let delta = b - a;
                    let n = camera.rotation.current.unit_vec();
                    let nn = n.rotate_90();

                    let position = (a + b) / r32(2.0);
                    let rotation = camera.rotation.current;
                    let width = vec2::dot(delta, n).abs();
                    let height = vec2::dot(delta, nn).abs();

                    Collider {
                        position,
                        rotation,
                        shape: Shape::Rectangle { width, height },
                    }
                };
                extra.clear();

                if let Some(waypoints) = &level_editor.level_state.waypoints {
                    // Look for waypoints to select
                    for waypoint in &waypoints.points {
                        if waypoint.visible
                            && let Some(id) = waypoint.original
                            && area.contains(waypoint.control.position)
                        {
                            extra.add_waypoint(waypoints.light, id);
                        }
                    }
                } else {
                    // Look for lights to select
                    for (i, event) in level_editor.level.events.iter().enumerate() {
                        if let Event::Light(light) = &event.event {
                            let time = level_editor.current_time.target - event.time;
                            if time >= Time::ZERO && time <= light.movement.duration() {
                                let baked = self.interpolation_cache.get_or_bake(&light.movement);
                                let transform = light.movement.get_baked(time, baked);
                                if area.contains(transform.translation) {
                                    let id = LightId { event: i };
                                    extra.add_light(id);
                                }
                            }
                        }
                    }
                }

                // Set selection
                let mut selection = original.clone();
                selection.merge(extra.clone());
                actions.push(LevelAction::SetSelection(selection).into());
            }
            &mut DragTarget::Camera { initial_center } => {
                if !drag.moved {
                    return actions;
                }

                let camera = &level_editor.model.camera;

                let from = drag.from_screen;
                let from = camera
                    .screen_to_world(self.framebuffer_size.as_f32(), from)
                    .as_r32();

                let to = self.ui_context.cursor.position;
                let to = camera
                    .screen_to_world(self.framebuffer_size.as_f32(), to)
                    .as_r32();

                let mut target = initial_center + from - to;
                if self.editor.snap_to_grid.temporary {
                    target = self.snap_pos_grid(target);
                }

                actions.push(LevelAction::CameraPan(Change::Set(target)).into());
            }
            DragTarget::Light {
                lights,
                light_anchor,
                anchor_offset,
                anchor_offset_time,
                ..
            } => {
                if !drag.moved {
                    return actions;
                }
                let Some((anchor_time, anchor_pos)) = level_editor
                    .level
                    .events
                    .get(light_anchor.event)
                    .and_then(|event| {
                        if let Event::Light(light) = &event.event {
                            Some((event.time, light.movement.initial.transform.translation))
                        } else {
                            None
                        }
                    })
                else {
                    return actions;
                };
                let shift_position =
                    self.editor.cursor_world_pos_snapped - anchor_pos + *anchor_offset;
                let shift_time =
                    level_editor.current_time.target - anchor_time + *anchor_offset_time;
                actions.push(
                    LevelAction::list_with(
                        HistoryLabel::Drag,
                        lights.iter().flat_map(|light| {
                            let event = level_editor.level.events.get(light.id.event)?;
                            let mut time = event.time + shift_time;
                            if level_editor
                                .level
                                .timing
                                .is_beat_aligned(event.time)
                                .is_some()
                            {
                                time = level_editor.level.timing.snap_to_best_alignment(time).0;
                            }
                            Some(LevelAction::MoveLight(
                                light.id,
                                Change::Set(time),
                                Change::Add(shift_position),
                            ))
                        }),
                    )
                    .into(),
                );
            }
            DragTarget::WaypointMove {
                light,
                waypoints,
                anchor,
                anchor_offset,
                anchor_offset_time,
            } => {
                if !drag.moved {
                    return actions;
                }
                let Some((anchor_time, anchor_pos)) = level_editor
                    .level
                    .events
                    .get(light.event)
                    .and_then(|event| {
                        let Event::Light(light) = &event.event else {
                            return None;
                        };
                        let waypoint = light.movement.get_frame(*anchor)?;
                        let time = event.time + light.movement.get_time(*anchor)?;
                        Some((time, waypoint.translation))
                    })
                else {
                    return actions;
                };
                let shift_position =
                    self.editor.cursor_world_pos_snapped - anchor_pos + *anchor_offset;
                let shift_time =
                    level_editor.current_time.target - anchor_time + *anchor_offset_time;
                actions.push(
                    LevelAction::MoveWaypoint(
                        *light,
                        waypoints
                            .iter()
                            .flat_map(|waypoint| {
                                let event = level_editor.level.events.get(light.event)?;
                                let Event::Light(light) = &event.event else {
                                    return None;
                                };
                                let orig_time =
                                    event.time + light.movement.get_time(waypoint.id)?;
                                let mut time = orig_time + shift_time;
                                if level_editor
                                    .level
                                    .timing
                                    .is_beat_aligned(orig_time)
                                    .is_some()
                                {
                                    time = level_editor.level.timing.snap_to_best_alignment(time).0;
                                }
                                Some((waypoint.id, Change::Set(time), Change::Add(shift_position)))
                            })
                            .collect(),
                    )
                    .into(),
                );
            }
            &mut DragTarget::WaypointScale {
                light,
                waypoint,
                initial_scale,
                scale_direction,
            } => {
                if !drag.moved {
                    return actions;
                }
                let delta = self.editor.cursor_world_pos - drag.from_world_raw;
                let delta = vec2::dot(delta, scale_direction);
                let target = initial_scale + delta;
                // TODO: scale snap
                // if self.editor.snap_to_grid {
                //     target = self.snap_distance_grid(target * r32(2.0)) / r32(2.0);
                // }
                actions
                    .push(LevelAction::ScaleWaypoint(light, waypoint, Change::Set(target)).into());
            }
            DragTarget::SelectionAreaTimeline { .. } => {
                // updates are done in the timeline widget
            }
            DragTarget::TimelineEvent { .. } => {
                // updates are done in the timeline widget
            }
        }

        actions
    }

    fn game_cursor_down(&self, button: geng::MouseButton) -> Vec<EditorStateAction> {
        let mut actions = vec![];

        let Some(level_editor) = &self.editor.level_edit else {
            return actions;
        };

        if let geng::MouseButton::Middle = button {
            actions.push(EditorStateAction::StartDrag(DragTarget::Camera {
                initial_center: level_editor.model.camera.center.target,
            }));
            return actions;
        }

        match &level_editor.state {
            EditingState::Idle => {
                if button == geng::MouseButton::Left && self.ui_context.mods.shift {
                    // Shift+LMB is always a selection
                    actions.push(EditorStateAction::StartDrag(DragTarget::SelectionArea {
                        original: level_editor.selection.clone(),
                        extra: Selection::Empty,
                    }));
                } else if let Some(event) = level_editor.level_state.hovered_event() {
                    // Clicked on an light
                    let light_id = LightId { event };
                    if let Some(e) = level_editor.level.events.get(event)
                        && let Event::Light(light) = &e.event
                    {
                        let light_anchor = light_id;
                        match button {
                            geng::MouseButton::Left => {
                                // Left click
                                let mut selection =
                                    if level_editor.selection.is_light_selected(light_id) {
                                        // Drag all selected
                                        level_editor.selection.clone()
                                    } else {
                                        // Select single light
                                        Selection::Empty
                                    };
                                selection.add_light(light_id);
                                let lights = selection.all_lights(&level_editor.level);
                                actions.push(LevelAction::SetSelection(selection.clone()).into());

                                let anchor_offset = light.movement.initial.transform.translation
                                    - light
                                        .movement
                                        .get(level_editor.current_time.target - e.time)
                                        .translation;

                                let double = level_editor.selection.is_light_selected(light_id);
                                let target = DragTarget::Light {
                                    double,
                                    lights: lights.into_iter().map(|id| DragLight { id }).collect(),
                                    light_anchor,
                                    anchor_offset,
                                    anchor_offset_time: e.time - level_editor.current_time.target,
                                };
                                actions.push(EditorStateAction::StartDrag(target));
                            }
                            geng::MouseButton::Middle => {}
                            geng::MouseButton::Right => {
                                // Right click
                                let lights = if level_editor.selection.is_light_selected(light_id) {
                                    match &level_editor.selection {
                                        Selection::Empty => vec![],
                                        Selection::Lights(vec) => vec.clone(),
                                        Selection::Waypoints(light_id, _) => vec![*light_id],
                                        Selection::Events(_) => vec![],
                                    }
                                } else {
                                    actions.push(
                                        LevelAction::SelectLight(SelectMode::Set, vec![light_id])
                                            .into(),
                                    );
                                    vec![light_id]
                                };
                                // let anchor = light
                                //     .movement
                                //     .get(level_editor.current_time.target - e.time)
                                //     .translation;
                                let anchor = vec2::ZERO;
                                actions.push(EditorStateAction::ContextMenu(
                                    self.ui_context.cursor.position,
                                    vec![
                                        (
                                            "Copy".into(),
                                            LevelAction::CopySelection(
                                                level_editor.selection.clone(),
                                            )
                                            .into(),
                                        ),
                                        ("Paste".into(), LevelAction::Paste.into()),
                                        (
                                            "Flip horizontally".into(),
                                            LevelAction::list(
                                                lights.iter().copied().map(|id| {
                                                    LevelAction::FlipHorizontal(id, anchor)
                                                }),
                                            )
                                            .into(),
                                        ),
                                        (
                                            "Flip vertically".into(),
                                            LevelAction::list(
                                                lights.iter().copied().map(|id| {
                                                    LevelAction::FlipVertical(id, anchor)
                                                }),
                                            )
                                            .into(),
                                        ),
                                        (
                                            "Delete".into(),
                                            LevelAction::list(
                                                lights
                                                    .iter()
                                                    .copied()
                                                    .map(LevelAction::DeleteLight),
                                            )
                                            .into(),
                                        ),
                                    ],
                                ));
                            }
                        }
                    }
                } else {
                    // Clicked on empty space - deselect
                    match button {
                        geng::MouseButton::Right => {
                            actions.push(LevelAction::Deselect.into());
                            actions.push(EditorStateAction::ContextMenu(
                                self.ui_context.cursor.position,
                                vec![("Paste".into(), LevelAction::Paste.into())],
                            ));
                        }
                        geng::MouseButton::Left => {
                            let original = if self.ui_context.mods.shift {
                                level_editor.selection.clone()
                            } else {
                                actions.push(LevelAction::Deselect.into());
                                Selection::Empty
                            };
                            actions.push(EditorStateAction::StartDrag(DragTarget::SelectionArea {
                                original,
                                extra: Selection::Empty,
                            }));
                        }
                        geng::MouseButton::Middle => {
                            actions.push(LevelAction::Deselect.into());
                        }
                    }
                }
            }
            EditingState::Place { .. } => {
                if let geng::MouseButton::Left = button {
                    actions
                        .push(LevelAction::PlaceLight(self.editor.cursor_world_pos_snapped).into());
                }
            }
            EditingState::Playing { .. } => {}
            EditingState::Waypoints { state, .. } => match state {
                WaypointsState::Idle => {
                    if button == geng::MouseButton::Left {
                        if self.ui_context.mods.shift {
                            // Shift+LMB is always a selection
                            actions.push(EditorStateAction::StartDrag(DragTarget::SelectionArea {
                                original: level_editor.selection.clone(),
                                extra: Selection::Empty,
                            }));
                        } else if let Some(waypoints) = &level_editor.level_state.waypoints {
                            if let Some(hovered) =
                                waypoints.hovered.and_then(|i| waypoints.points.get(i))
                            {
                                // Clicked on a waypoint
                                if let Some(waypoint) = hovered.original
                                    && let Some(event) =
                                        level_editor.level.events.get(waypoints.light.event)
                                {
                                    self.click_waypoint(
                                        waypoints,
                                        hovered,
                                        event,
                                        waypoint,
                                        button,
                                        &mut actions,
                                    );
                                }
                            } else {
                                // Clicked on empty space - deselect
                                let original = if self.ui_context.mods.shift {
                                    level_editor.selection.clone()
                                } else {
                                    actions.push(LevelAction::DeselectWaypoint.into());
                                    Selection::Lights(vec![waypoints.light])
                                };
                                actions.push(EditorStateAction::StartDrag(
                                    DragTarget::SelectionArea {
                                        original,
                                        extra: Selection::Empty,
                                    },
                                ));
                            }
                        }
                    }
                }
                WaypointsState::New => {
                    if let geng::MouseButton::Left = button {
                        actions.push(
                            LevelAction::PlaceWaypoint(self.editor.cursor_world_pos_snapped).into(),
                        );
                    }
                }
            },
        }
        actions
    }

    fn click_waypoint(
        &self,
        waypoints: &Waypoints,
        edit: &WaypointEdit,
        event: &TimedEvent,
        waypoint_id: WaypointId,
        button: geng::MouseButton,
        actions: &mut Vec<EditorStateAction>,
    ) {
        let Some(level_editor) = &self.editor.level_edit else {
            return;
        };
        let Event::Light(light_event) = &event.event else {
            return;
        };
        let Some(_frame) = light_event.movement.get_frame(waypoint_id) else {
            return;
        };

        match button {
            geng::MouseButton::Left => {
                let mut selection = if level_editor
                    .selection
                    .is_waypoint_selected(waypoints.light, waypoint_id)
                {
                    // Drag all selected
                    level_editor.selection.clone()
                } else {
                    // Select single light
                    Selection::Empty
                };
                selection.add_waypoint(waypoints.light, waypoint_id);
                let selected = match &selection {
                    Selection::Waypoints(light_id, selected) if *light_id == waypoints.light => {
                        selected.clone()
                    }
                    _ => vec![],
                };
                actions.push(
                    LevelAction::SelectWaypoint(
                        SelectMode::Set,
                        waypoints.light,
                        selected.clone(),
                        false,
                    )
                    .into(),
                );
                // TODO: drag scaling
                // if self.ui_context.mods.shift {
                //     let delta = self.editor.cursor_world_pos - frame.translation;
                //     let scale_direction = match light_event.shape {
                //         Shape::Circle { .. } => delta,
                //         Shape::Line { .. } => {
                //             let dir = frame.rotation.unit_vec();
                //             let normal = vec2(dir.y, -dir.x);
                //             let side = vec2::dot(normal, delta).signum();
                //             normal * side
                //         }
                //         Shape::Rectangle { width, height } => {
                //             let delta_pos = delta.rotate(-frame.rotation);
                //             let size = vec2(width, height);

                //             let mut angle =
                //                 delta_pos.arg().normalized_pi() - Angle::from_degrees(r32(45.0));
                //             if angle.abs() > Angle::from_degrees(r32(90.0)) {
                //                 angle -=
                //                     Angle::from_degrees(r32(180.0) * angle.as_radians().signum());
                //             }
                //             let angle = angle + Angle::from_degrees(r32(45.0));

                //             let dir = if angle < size.arg().normalized_pi() {
                //                 // On the right (vertical) side
                //                 frame.rotation.unit_vec()
                //             } else {
                //                 // On the top (horizontal) side
                //                 frame.rotation.unit_vec().rotate_90()
                //             };
                //             let side = vec2::dot(dir, delta).signum();
                //             dir * side
                //         }
                //     };
                //     actions.push(EditorStateAction::StartDrag(DragTarget::WaypointScale {
                //         light: waypoints.light,
                //         waypoint,
                //         initial_scale: frame.scale,
                //         scale_direction,
                //     }));
                // } else
                {
                    let anchor = waypoint_id;
                    let align_pos = if edit.control.contains(self.editor.cursor_world_pos) {
                        edit.control.position
                    } else if edit.actual.contains(self.editor.cursor_world_pos) {
                        edit.actual.position
                    } else {
                        edit.control.position
                    };
                    let align_time = level_editor
                        .level
                        .events
                        .get(waypoints.light.event)
                        .and_then(|event| {
                            if let Event::Light(light) = &event.event {
                                Some(event.time + light.movement.get_time(waypoint_id)?)
                            } else {
                                None
                            }
                        })
                        .unwrap_or(level_editor.current_time.target);
                    let drag_waypoints =
                        selected.into_iter().map(|id| DragWaypoint { id }).collect();
                    actions.push(EditorStateAction::StartDrag(DragTarget::WaypointMove {
                        light: waypoints.light,
                        waypoints: drag_waypoints,
                        anchor,
                        anchor_offset: edit.control.position - align_pos,
                        anchor_offset_time: align_time - level_editor.current_time.target,
                    }));
                }
            }
            geng::MouseButton::Middle => {}
            geng::MouseButton::Right => {
                // TODO: context menu
            }
        }
    }

    // NOTE: `&mut self` to use the cache
    fn rotate(&mut self, actions: &mut Vec<EditorStateAction>, rotate_by: Angle<Coord>) {
        let Some(level_editor) = &self.editor.level_edit else {
            return;
        };

        if let EditingState::Place { .. }
        | EditingState::Waypoints {
            state: WaypointsState::New,
            ..
        } = &level_editor.state
        {
            actions.push(LevelAction::RotatePlacement(rotate_by).into());
            return;
        }

        if let Selection::Waypoints(light_id, waypoints) = &level_editor.selection
            && let Some(event) = level_editor.level.events.get(light_id.event)
            && let Event::Light(light) = &event.event
        {
            let scale = r32(waypoints.len() as f32).recip();
            let anchor = waypoints
                .iter()
                .flat_map(|selected| {
                    light
                        .movement
                        .get_frame(*selected)
                        .map(|frame| frame.translation * scale)
                })
                .fold(vec2::ZERO, Add::add);
            actions.push(
                LevelAction::list(waypoints.iter().copied().map(|id| {
                    LevelAction::RotateWaypointAround(*light_id, id, anchor, Change::Add(rotate_by))
                }))
                .into(),
            );
            return;
        }

        let lights = level_editor.selection.all_lights(&level_editor.level);
        if !lights.is_empty() {
            let scale = r32(lights.len() as f32).recip();
            let anchor = lights
                .iter()
                .flat_map(|selected| {
                    level_editor
                        .level
                        .events
                        .get(selected.event)
                        .and_then(|event| {
                            let Event::Light(light) = &event.event else {
                                return None;
                            };
                            let baked = self.interpolation_cache.get_or_bake(&light.movement);
                            let time = level_editor.current_time.target - event.time;
                            Some(light.movement.get_baked(time, baked).translation * scale)
                        })
                })
                .fold(vec2::ZERO, Add::add);
            actions.push(
                LevelAction::list(
                    lights
                        .iter()
                        .copied()
                        .map(|id| LevelAction::RotateLightAround(id, anchor, rotate_by)),
                )
                .into(),
            );
        }
    }

    fn get_anchor(&self) -> Option<(Vec<LightId>, vec2<Coord>)> {
        let level_editor = self.editor.level_edit.as_ref()?;
        let lights = level_editor.selection.all_lights(&level_editor.level);

        // TODO: option to flip around current position?
        // let event = level_editor.level.events.get(id.event)?;
        // let Event::Light(light) = &event.event else {
        //     return None;
        // };
        // let anchor = light
        //     .movement
        //     .get(level_editor.current_time.target - event.time)
        //     .translation;

        let anchor = vec2::ZERO;
        Some((lights.clone(), anchor))
    }
}
