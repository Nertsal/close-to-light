use super::*;

use crate::ui::UiWindow;

use ctl_local::{CachedGroup, SavedScore, fs::LocalLevelId};
use ctl_ui::util::ScrollState;

const ALL_DEMO_SETS: [Id; 4] = [1, 2, 4, 5];
const ALL_RELEASE_SETS: [Id; 4] = [7, 8, 9, 10];

pub struct LevelSelectUI {
    // geng: Geng,
    assets: Rc<Assets>,
    pub state: WidgetState,

    pub active_filter: LevelsFilter,
    pub tab_filter_demo: ToggleButtonWidget,
    pub tab_filter_custom: ToggleButtonWidget,
    pub tab_filter_all: ToggleButtonWidget,
    pub tab_new: IconButtonWidget,
    pub tab_import: IconButtonWidget,
    pub tooltip: TextWidget,

    pub tab_levels: TextWidget,
    pub light_level: SelectLightUi,
    pub tab_diffs: TextWidget,
    pub light_diff: SelectLightUi,
    pub separator_level: WidgetState,
    pub separator_diff: WidgetState,

    pub levels_area: WidgetState,
    pub levels_scroll: ScrollState,
    pub levels: Vec<ItemLevelWidget>,

    pub diffs_area: WidgetState,
    pub diffs_scroll: ScrollState,
    pub diffs: Vec<ItemDiffWidget>,

    pub no_diffs: TextWidget,
    pub no_level_selected: TextWidget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelsFilter {
    All,
    Official,
    Custom,
}

pub struct SelectLightUi {
    pub radius: f32,
    pub pos_x: f32,
    pub light_y: SecondOrderState<f32>,
    // pub telegraph_y: ctl_util::Lerp<f32>,
}

impl Default for SelectLightUi {
    fn default() -> Self {
        Self {
            radius: 0.0,
            pos_x: 0.0,
            light_y: SecondOrderState::new(3.0, 1.0, 0.0, 0.0),
            // telegraph_y: ctl_util::Lerp::new_smooth(0.25, 0.0, 0.0),
        }
    }
}

impl SelectLightUi {
    pub fn update(&mut self, delta_time: f32, bounds: RangeInclusive<f32>) {
        self.light_y.target = self.light_y.target.clamp(*bounds.start(), *bounds.end());
        self.light_y.update(delta_time);
        if self.light_y.current < *bounds.start() {
            self.light_y.snap_to(*bounds.start(), delta_time);
        } else if self.light_y.current > *bounds.end() {
            self.light_y.snap_to(*bounds.end(), delta_time);
        }
        // self.telegraph_y.update(delta_time);
    }
}

#[derive(Debug, Clone, Copy)]
pub enum LevelSelectAction {
    EditDifficulty(Index, usize),
    DeleteDifficulty(Index, usize),
    #[cfg(feature = "online")]
    SyncGroup(Index),
    EditGroup(Index),
    DeleteGroup(Index),
}

impl LevelSelectUI {
    pub fn new(_geng: &Geng, assets: &Rc<Assets>) -> Self {
        Self {
            // geng: geng.clone(),
            assets: assets.clone(),
            state: WidgetState::new(),

            active_filter: LevelsFilter::Official,
            tab_filter_demo: ToggleButtonWidget::new("").with_icon(assets.atlas.light()),
            tab_filter_custom: ToggleButtonWidget::new("").with_icon(assets.atlas.wrench()),
            tab_filter_all: ToggleButtonWidget::new("").with_icon(assets.atlas.all()),
            tab_new: IconButtonWidget::new_normal(assets.atlas.plus()),
            tab_import: IconButtonWidget::new_normal(assets.atlas.import()),
            tooltip: TextWidget::new("<tooltip>"),

            tab_levels: TextWidget::new("Level"),
            light_level: SelectLightUi::default(),
            tab_diffs: TextWidget::new("Difficulty"),
            light_diff: SelectLightUi::default(),
            separator_level: WidgetState::new(),
            separator_diff: WidgetState::new(),

            levels_area: WidgetState::new(),
            levels_scroll: ScrollState::new(),
            levels: Vec::new(),

            diffs_area: WidgetState::new(),
            diffs_scroll: ScrollState::new(),
            diffs: Vec::new(),

            no_diffs: TextWidget::new("Create a Difficulty in the editor\n(right click to open)"),
            no_level_selected: TextWidget::new("Select a level\n<-"),
        }
    }

    pub fn update(
        &mut self,
        main: Aabb2<f32>,
        state: &mut MenuState,
        context: &mut UiContext,
    ) -> Option<LevelSelectAction> {
        self.state.update(main, context);
        let light_bounds = self
            .state
            .position
            .extend_symmetric(-vec2(0.0, 2.0) * context.layout_size);
        let light_range = light_bounds.min.y..=light_bounds.max.y;
        self.light_level
            .update(context.delta_time, light_range.clone());
        self.light_diff.update(context.delta_time, light_range);

        // Filter tabs on the side
        let filter_size = vec2(1.0, 1.2) * context.font_size;
        let filter_tabs_area = main
            .clone()
            .cut_left(filter_size.x)
            .translate(vec2(-filter_size.x + context.font_size * 0.25, 0.0))
            .extend_symmetric(-vec2(0.0, context.layout_size * 0.5));

        let mut tooltip = None;
        let tab_spacing = filter_size.y + context.font_size * 0.5;
        let filter_tabs = Aabb2::point(filter_tabs_area.center())
            .extend_symmetric(filter_size / 2.0 + vec2::splat(context.font_size * 0.2))
            .stack_aligned(vec2(0.0, -tab_spacing), 3, vec2(0.0, 0.5));
        let bottom_tab = filter_tabs.last().map_or(filter_tabs_area.center(), |pos| {
            pos.align_pos(vec2(0.5, 0.5))
        });
        for ((tab, filter), pos) in [
            (&mut self.tab_filter_demo, LevelsFilter::Official),
            (&mut self.tab_filter_custom, LevelsFilter::Custom),
            (&mut self.tab_filter_all, LevelsFilter::All),
        ]
        .into_iter()
        .zip(filter_tabs)
        {
            tab.selected = self.active_filter == filter;
            tab.update(pos, context);
            if tab.selected {
                self.active_filter = filter;
            }

            // Hover tooltip
            if tab.state.hovered {
                let msg = match filter {
                    LevelsFilter::All => "All Levels",
                    LevelsFilter::Official => {
                        if cfg!(feature = "demo") {
                            "Demo Levels"
                        } else {
                            "Official Levels"
                        }
                    }
                    LevelsFilter::Custom => "Custom Levels",
                };
                tooltip = Some((tab.state.position, msg));
            }
        }

        // Create level
        let plus = Aabb2::point(bottom_tab - vec2(0.0, 2.0) * context.font_size)
            .extend_symmetric(filter_size / 2.0 + vec2::splat(context.font_size * 0.2));
        self.tab_new.update(plus, context);
        if self.tab_new.icon.state.hovered {
            tooltip = Some((self.tab_new.icon.state.position, "Create Level"));
        }
        if self.tab_new.icon.state.mouse_left.clicked {
            #[cfg(not(feature = "editor"))]
            state.editor_not_available();
            #[cfg(feature = "editor")]
            state.popup_confirm(
                ConfirmAction::CreateLevel,
                "Create a new Custom Level",
                "Create",
                ThemeColor::Highlight,
                "Cancel",
            );
        }

        // Import level
        let import = Aabb2::point(bottom_tab - vec2(0.0, 2.0 * context.font_size + tab_spacing))
            .extend_symmetric(filter_size / 2.0 + vec2::splat(context.font_size * 0.2));
        self.tab_import.update(import, context);
        if self.tab_import.icon.state.hovered {
            tooltip = Some((self.tab_import.icon.state.position, "Import Level"));
        }
        if self.tab_import.icon.state.mouse_left.clicked {
            #[cfg(not(target_arch = "wasm32"))]
            state.import_level();
            #[cfg(target_arch = "wasm32")]
            state.popup_confirm_custom(
                ConfirmAction::Noop,
                "Oops!",
                "Importing levels is not supported on web",
                "Ok",
                ThemeColor::Light,
                "Fine",
            );
        }

        let mut main = main.extend_uniform(-context.font_size * 0.5);
        main.cut_top(context.layout_size * 1.5);
        let bar = main.cut_top(context.font_size * 1.2);
        main.cut_top(context.layout_size * 0.5);

        // Tab buttons
        let light_size = context.font_size;
        self.tabs(bar.extend_symmetric(-vec2(light_size, 0.0)), context);

        if self.light_level.pos_x == 0.0 {
            self.light_level
                .light_y
                .snap_to(bar.center().y, context.delta_time);
            // self.light_level.telegraph_y.snap_to(bar.center().y);
        }
        if self.light_diff.pos_x == 0.0 {
            self.light_diff
                .light_y
                .snap_to(bar.center().y, context.delta_time);
            // self.light_diff.telegraph_y.snap_to(bar.center().y);
        }

        let mut levels = main;
        let mut diffs = levels.split_right(0.5);
        let light_levels = levels.cut_left(light_size);
        let light_diffs = diffs.cut_right(light_size);
        self.light_level.pos_x = light_levels.center().x;
        self.light_level.radius = light_levels.width() * 0.4;
        self.light_diff.pos_x = light_diffs.center().x;
        self.light_diff.radius = light_diffs.width() * 0.4;

        // Levels and diffs
        let mut action = None;
        let act = self.layout_levels(levels, state, context, &mut tooltip);
        action = action.or(act);
        let act = self.layout_diffs(diffs, state, context, &mut tooltip);
        action = action.or(act);

        // tooltip
        if let Some((hovered, message)) = tooltip {
            self.tooltip.show();
            let size = vec2(2.0, 0.75) * context.font_size;
            let mut position = Aabb2::point(
                vec2(hovered.center().x, hovered.max.y)
                    + vec2(0.0, 0.25) * context.layout_size
                    + vec2(0.0, size.y / 2.0),
            )
            .extend_symmetric(size / 2.0);

            let offset = context.screen.min.x + context.layout_size * 0.25 - position.min.x;
            if offset > 0.0 {
                position = position.translate(vec2(offset, 0.0));
            }

            self.tooltip.update(position, &context.scale_font(0.5));
            self.tooltip.text = message.into();
        } else {
            self.tooltip.hide();
        }

        match state.switch_level {
            None => self.light_level.light_y.target = bar.center().y,
            Some(selected) => {
                if let Some(widget) = self.levels.iter().find(|level| level.index == selected) {
                    self.light_level.light_y.target = widget.state.position.center().y
                }
            }
        }
        match state.switch_diff {
            None => self.light_diff.light_y.target = bar.center().y,
            Some(selected) => {
                if let Some(widget) = self.diffs.iter().find(|diff| diff.index == selected) {
                    self.light_diff.light_y.target = widget.state.position.center().y
                }
            }
        }

        action
    }

    fn tabs(&mut self, main: Aabb2<f32>, context: &mut UiContext) {
        // let mut sep_diff = main.align_aabb(sep_size, vec2(0.5, 0.0));
        // let sep_level = sep_diff.split_left(0.5);
        // self.separator_level
        //     .update(sep_level.extend_right(-context.layout_size), context);
        // self.separator_diff
        //     .update(sep_diff.extend_left(-context.layout_size), context);

        let mut tab_level = main;
        let tab_diff = tab_level.split_right(0.5);
        self.tab_levels.update(tab_level, context);
        self.tab_diffs.update(tab_diff, context);

        let sep_height = 0.1 * context.layout_size;
        let sep_level =
            tab_level.align_aabb(vec2(tab_level.width() * 1.0, sep_height), vec2(0.5, 0.0));
        let sep_diff =
            tab_diff.align_aabb(vec2(tab_level.width() * 0.75, sep_height), vec2(0.5, 0.0));

        self.separator_level.update(sep_level, context);
        self.separator_diff.update(sep_diff, context);
    }

    fn layout_levels(
        &mut self,
        main: Aabb2<f32>,
        state: &mut MenuState,
        context: &mut UiContext,
        tooltip: &mut Option<(Aabb2<f32>, &'static str)>,
    ) -> Option<LevelSelectAction> {
        self.levels_area.update(main, context);
        self.levels_scroll.drag(context, &self.levels_area);

        let local = state.context.local.inner.borrow();
        let groups: Vec<_> = local
            .groups
            .iter()
            .sorted_by_key(|(_, group)| group.local.meta.id)
            .filter(|(_, group)| match self.active_filter {
                LevelsFilter::All => true,
                LevelsFilter::Official => {
                    ALL_DEMO_SETS.contains(&group.local.meta.id)
                        || ALL_RELEASE_SETS.contains(&group.local.meta.id)
                }
                LevelsFilter::Custom => {
                    !ALL_DEMO_SETS.contains(&group.local.meta.id)
                        && !ALL_RELEASE_SETS.contains(&group.local.meta.id)
                }
            })
            .collect();

        // Synchronize vec length
        if self.levels.len() != groups.len() {
            self.levels = vec![
                ItemLevelWidget::new(&self.assets, "", Index::from_raw_parts(0, 0),);
                groups.len()
            ];
        }

        // Synchronize data
        let loaded = state.leaderboard.get_loaded();
        for (widget, &(group_id, cached)) in self.levels.iter_mut().zip(&groups) {
            let scores: Vec<_> = cached
                .local
                .meta
                .levels
                .iter()
                .map(|meta| {
                    let id = LocalLevelId::from_info(meta);
                    loaded.all_highscores.get(&id)
                })
                .collect();
            widget.sync(group_id, cached, &scores);
        }

        drop(loaded);
        drop(local);

        // Layout
        let spacing = vec2(1.0, 0.75) * context.layout_size;
        let main = main.translate(vec2(0.0, -self.levels_scroll.state.current));
        let item_size = vec2(main.width() - spacing.x, 1.3 * context.font_size);
        let rows = Aabb2::point(main.top_left() + vec2(spacing.x * 0.5, -item_size.y))
            .extend_positive(item_size)
            .stack(vec2(0.0, -item_size.y - spacing.y), self.levels.len());
        let content_size =
            rows.first().map_or(0.0, |row| row.max.y) - rows.last().map_or(0.0, |row| row.min.y);

        let mut action = None;
        for (widget, pos) in self.levels.iter_mut().zip(rows) {
            let act = widget.update(pos, context);
            action = action.or(act);
            if widget.state.mouse_left.clicked {
                state.select_level(widget.index);
                self.light_level.light_y.target = pos.center().y;
            }
            if widget.local.state.hovered {
                *tooltip = Some((widget.local.state.position, "local"));
            } else if widget.edited.state.hovered {
                *tooltip = Some((widget.edited.state.position, "modified"));
            }
            // if widget.state.hovered {
            //     self.light_level.telegraph_y.change_target(pos.center().y);
            // }
        }

        self.levels_scroll.overflow(
            context.delta_time,
            content_size,
            self.levels_area.position.height(),
        );

        action
    }

    fn layout_diffs(
        &mut self,
        main: Aabb2<f32>,
        state: &mut MenuState,
        context: &mut UiContext,
        tooltip: &mut Option<(Aabb2<f32>, &'static str)>,
    ) -> Option<LevelSelectAction> {
        self.diffs_area.update(main, context);
        self.diffs_scroll.drag(context, &self.diffs_area);

        let local = state.context.local.inner.borrow();
        let group_idx = state.switch_level;

        if group_idx.is_none() {
            self.no_level_selected.show();
            self.no_diffs.hide();
            let size = vec2(main.width().min(5.0), 1.2) * context.font_size;
            let pos = main
                .align_aabb(size, vec2(0.5, 1.0))
                .translate(vec2(0.0, -1.0) * context.font_size);
            self.no_level_selected.update(pos, context);
        } else {
            self.no_level_selected.hide();
        }

        let levels: Vec<_> = group_idx
            .and_then(|group| local.groups.get(group))
            .map(|group| {
                group
                    .local
                    .data
                    .levels
                    .iter()
                    .zip(&group.local.meta.levels)
                    .map(|(data, meta)| LevelFull {
                        meta: meta.clone(),
                        data: data.clone(),
                    })
            })
            .into_iter()
            .flatten()
            .collect();

        // Synchronize vec length
        if self.diffs.len() != levels.len() {
            if let Some(cached) = levels.first() {
                self.diffs = vec![
                    ItemDiffWidget::new(
                        &self.assets,
                        "",
                        Index::from_raw_parts(0, 0),
                        0,
                        cached.clone(),
                    );
                    levels.len()
                ];
            } else {
                self.diffs.clear();
            }
        }

        let group_idx = group_idx?;
        let group = state.context.local.get_group(group_idx)?;

        // Synchronize data
        let loaded = state.leaderboard.get_loaded();
        for (widget, (level_id, cached)) in self.diffs.iter_mut().zip(levels.iter().enumerate()) {
            let origin_hash = group.origin.as_ref().and_then(|info| {
                info.levels
                    .iter()
                    .find(|level| level.id == cached.meta.id)
                    .map(|level| &level.hash)
            });
            let edited = origin_hash.is_some_and(|hash| {
                Some(hash)
                    != group
                        .local
                        .meta
                        .levels
                        .get(level_id)
                        .map(|level| &level.hash)
            });
            let local_score = loaded
                .all_highscores
                .get(&LocalLevelId::from_info(&cached.meta));
            widget.sync(
                group_idx,
                level_id,
                &group,
                cached,
                local_score,
                edited,
                context,
            );
        }

        drop(loaded);
        drop(local);

        if self.diffs.is_empty() {
            self.no_diffs.show();
            let size = vec2(main.width().min(8.0), 2.4) * context.font_size;
            let pos = main
                .align_aabb(size, vec2(0.5, 1.0))
                .translate(vec2(0.0, -1.0) * context.font_size);
            self.no_diffs.update(pos, context);
        } else {
            self.no_diffs.hide();
        }

        // Layout
        let spacing = vec2(1.0, 0.75) * context.layout_size;
        let main = main.translate(vec2(0.0, -self.diffs_scroll.state.current));
        let item_size = vec2(main.width() - spacing.x * 4.0, 1.15 * context.font_size);
        let rows = Aabb2::point(main.top_right() + vec2(-main.width() / 2.0, -item_size.y * 0.5))
            .extend_symmetric(item_size / 2.0)
            .stack(vec2(0.0, -item_size.y - spacing.y), self.diffs.len());
        let content_size =
            rows.first().map_or(0.0, |row| row.max.y) - rows.last().map_or(0.0, |row| row.min.y);

        let mut action = None;
        for (widget, pos) in self.diffs.iter_mut().zip(rows) {
            let act = widget.update(pos, context);
            action = action.or(act);
            if widget.state.mouse_left.clicked {
                state.select_difficulty(widget.index);
                self.light_diff.light_y.target = pos.center().y;
            }
            if widget.local.state.hovered {
                *tooltip = Some((widget.local.state.position, "local"));
            } else if widget.edited.state.hovered {
                *tooltip = Some((widget.edited.state.position, "modified"));
            }
            // if widget.state.hovered {
            //     self.light_diff.telegraph_y.change_target(pos.center().y);
            // }
        }

        self.diffs_scroll.overflow(
            context.delta_time,
            content_size,
            self.diffs_area.position.height(),
        );

        action
    }
}

#[derive(Clone)]
pub struct ItemLevelWidget {
    pub state: WidgetState,
    pub iconless_state: WidgetState,
    pub edited: IconWidget,
    pub local: IconWidget,
    pub menu: ItemMenuWidget,
    pub text: TextWidget,
    pub index: Index,
    pub diffs: Vec<(WidgetState, Option<SavedScore>)>,
}

impl ItemLevelWidget {
    pub fn new(assets: &Rc<Assets>, text: impl Into<Name>, index: Index) -> Self {
        let menu = ItemMenuWidget::new(assets);
        Self {
            state: WidgetState::new().with_sfx(WidgetSfxConfig::all()),
            iconless_state: WidgetState::new().with_sfx(WidgetSfxConfig::all()),
            edited: IconWidget::new(assets.atlas.star()),
            local: IconWidget::new(assets.atlas.local()),
            menu,
            text: TextWidget::new(text).aligned(vec2(0.5, 0.0)),
            index,
            diffs: Vec::new(),
        }
    }

    pub fn sync(
        &mut self,
        group_id: Index,
        cached: &CachedGroup,
        local_highscores: &[Option<&SavedScore>],
    ) {
        if cached.local.loaded_from_assets {
            // Cannot delete built-in levels
            self.menu.delete.hide();
        } else {
            self.menu.delete.show();
        }
        if cfg!(feature = "online") && !cfg!(feature = "demo") && !cfg!(feature = "beta") {
            self.menu.sync.show();
        } else {
            // Cannot synchronise in offline mode or demo
            self.menu.sync.hide();
        }

        self.index = group_id;
        self.text.text = cached
            .local
            .music
            .as_ref()
            .map(|music| music.meta.name.clone())
            .unwrap_or_else(|| cached.local.meta.owner.name.clone());
        if cached.local.meta.id == 0 {
            self.local.show();
            self.edited.hide();
        } else {
            self.local.hide();
            if cached
                .origin
                .as_ref()
                .is_some_and(|info| info.hash != cached.local.meta.hash)
            {
                self.edited.show();
            } else {
                self.edited.hide();
            }
        }

        if self.diffs.len() > local_highscores.len() {
            self.diffs.drain(local_highscores.len()..);
        } else {
            self.diffs.extend(
                (self.diffs.len()..local_highscores.len()).map(|_| (WidgetState::new(), None)),
            );
        }
        for ((_, color), score) in self.diffs.iter_mut().zip(local_highscores) {
            *color = score.cloned();
        }
    }

    fn update(
        &mut self,
        mut position: Aabb2<f32>,
        context: &mut UiContext,
    ) -> Option<LevelSelectAction> {
        if self.state.mouse_right.clicked && (!cfg!(feature = "demo") || cfg!(feature = "editor")) {
            // Disabled in demo
            self.menu.window.request = Some(WidgetRequest::Open);
            self.menu.show();
        } else if !self.state.hovered && !self.menu.state.hovered {
            self.menu.window.request = Some(WidgetRequest::Close);
        }
        self.menu.update(position, context);
        if self.menu.state.hovered {
            context.update_focus(true);
        }

        self.state.update(position, context);

        let widgets = [&mut self.edited, &mut self.local];
        if widgets.iter().any(|widget| widget.state.visible) {
            let icons = position
                .cut_left(position.height() / 2.0)
                .extend_left(-context.font_size * 0.2)
                .extend_symmetric(-vec2(0.0, context.font_size * 0.15));
            let positions = icons.split_rows(widgets.len());
            for (widget, pos) in widgets.into_iter().zip(positions) {
                widget.update(pos, context);
            }
        }

        self.iconless_state.update(position, context);

        if !self.diffs.is_empty() {
            position.cut_bottom(context.font_size * 0.15);
            let diffs = position
                .cut_bottom(context.font_size * 0.3)
                .extend_symmetric(-vec2(context.font_size * 0.2, 0.0));
            let diffs = diffs.split_columns(self.diffs.len());
            for ((widget, _), pos) in self.diffs.iter_mut().zip(diffs) {
                let pos = pos.extend_symmetric(-vec2(0.1, 0.05) * context.font_size);
                widget.update(pos, context);
            }
            position.cut_bottom(-context.font_size * 0.05);
            self.text.align(vec2(0.5, 0.0));
        } else {
            self.text.align(vec2(0.5, 0.5));
        }

        self.text.update(position, &context.scale_font(0.9));

        let mut action = None;
        if self.menu.edit.icon.state.mouse_left.clicked {
            action = Some(LevelSelectAction::EditGroup(self.index));
        } else if self.menu.sync.icon.state.mouse_left.clicked {
            #[cfg(feature = "online")]
            {
                action = Some(LevelSelectAction::SyncGroup(self.index));
            }
        } else if self.menu.delete.icon.state.mouse_left.clicked {
            action = Some(LevelSelectAction::DeleteGroup(self.index));
        }
        action
    }
}

#[derive(Clone)]
pub struct ItemDiffWidget {
    pub state: WidgetState,
    pub iconless_state: WidgetState,
    pub edited: IconWidget,
    pub local: IconWidget,
    pub text: TextWidget,
    pub group: Index,
    pub index: usize,
    pub level: LevelFull,
    pub grade: IconWidget,
    pub menu: ItemMenuWidget,
}

impl ItemDiffWidget {
    pub fn new(
        assets: &Rc<Assets>,
        text: impl Into<Name>,
        group: Index,
        index: usize,
        level: LevelFull,
    ) -> Self {
        let mut menu = ItemMenuWidget::new(assets);
        menu.sync.hide();

        Self {
            state: WidgetState::new().with_sfx(WidgetSfxConfig::all()),
            iconless_state: WidgetState::new(),
            edited: IconWidget::new(assets.atlas.star()),
            local: IconWidget::new(assets.atlas.local()),
            text: TextWidget::new(text).aligned(vec2(0.5, 0.5)),
            group,
            index,
            level,
            grade: IconWidget::new(assets.atlas.grade_s()),
            menu,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn sync(
        &mut self,
        group_idx: Index,
        level_index: usize,
        group: &CachedGroup,
        cached: &LevelFull,
        local_highscore: Option<&SavedScore>,
        edited: bool,
        context: &UiContext,
    ) {
        if (cfg!(feature = "steam") || cfg!(feature = "itch")) && group.local.loaded_from_assets {
            // Cannot delete diffs of built-in levels
            // Unless in a local build
            self.menu.delete.hide();
        } else {
            self.menu.delete.show();
        }

        self.index = level_index;
        self.group = group_idx;
        self.level = cached.clone();
        self.text.text = cached.meta.name.clone();
        if cached.meta.id == 0 {
            self.local.show();
            self.edited.hide();
        } else {
            self.local.hide();
            if edited {
                self.edited.show();
            } else {
                self.edited.hide();
            }
        }

        match local_highscore {
            Some(highscore) => {
                let grade = highscore
                    .meta
                    .score
                    .calculate_grade(highscore.meta.completion);
                self.grade.texture = context.context.assets.get_grade(grade);
                self.grade.color = match grade {
                    ScoreGrade::F => ThemeColor::Danger,
                    _ => ThemeColor::Highlight,
                };
                self.grade.show();
            }
            None => {
                self.grade.hide();
            }
        }
    }

    fn update(
        &mut self,
        mut position: Aabb2<f32>,
        context: &mut UiContext,
    ) -> Option<LevelSelectAction> {
        if self.state.mouse_right.clicked && (!cfg!(feature = "demo") || cfg!(feature = "editor")) {
            // Disabled in demo
            self.menu.window.request = Some(WidgetRequest::Open);
            self.menu.show();
        } else if !self.state.hovered && !self.menu.state.hovered {
            self.menu.window.request = Some(WidgetRequest::Close);
        }
        self.menu.window.update(context.delta_time);
        if self.menu.window.show.time.is_min() {
            self.menu.hide();
        }
        self.menu.update(position, context);
        if self.menu.state.hovered {
            context.update_focus(true);
        }

        self.state.update(position, context);

        let grade = position
            .align_aabb(vec2::splat(position.height()), vec2(1.0, 0.5))
            .translate(vec2(position.height(), 0.0));
        self.grade.update(grade, context);

        let widgets = [&mut self.edited, &mut self.local];
        if widgets.iter().any(|widget| widget.state.visible) {
            let icons = position
                .cut_left(position.height() / 2.0)
                .extend_left(-context.font_size * 0.2)
                .extend_symmetric(-vec2(0.0, context.font_size * 0.15));
            let positions = icons.split_rows(widgets.len());
            for (widget, pos) in widgets.into_iter().zip(positions) {
                widget.update(pos, context);
            }
        }

        self.iconless_state.update(position, context);
        self.text.update(position, &context.scale_font(0.9));

        let mut action = None;
        if self.menu.edit.icon.state.mouse_left.clicked {
            action = Some(LevelSelectAction::EditDifficulty(self.group, self.index));
        } else if self.menu.sync.icon.state.mouse_left.clicked {
            #[cfg(feature = "online")]
            {
                action = Some(LevelSelectAction::SyncGroup(self.group));
            }
        } else if self.menu.delete.icon.state.mouse_left.clicked {
            action = Some(LevelSelectAction::DeleteDifficulty(self.group, self.index));
        }
        action
    }
}

#[derive(Clone)]
pub struct ItemMenuWidget {
    pub window: UiWindow<()>,
    pub state: WidgetState,
    pub sync: IconButtonWidget,
    pub edit: IconButtonWidget,
    pub delete: IconButtonWidget,
}

impl ItemMenuWidget {
    pub fn new(assets: &Rc<Assets>) -> Self {
        Self {
            window: UiWindow::new((), 0.15),
            state: WidgetState::new(),
            sync: IconButtonWidget::new_normal(assets.atlas.reset()),
            edit: IconButtonWidget::new_normal(assets.atlas.edit()),
            delete: IconButtonWidget::new_danger(assets.atlas.trash()),
        }
    }
}

impl WidgetOld for ItemMenuWidget {
    fn state_mut(&mut self) -> &mut WidgetState {
        &mut self.state
    }

    fn update(&mut self, position: Aabb2<f32>, context: &mut UiContext) {
        self.window.update(context.delta_time);
        if self.window.show.time.is_min() {
            self.hide();
        }

        let mut columns: Vec<_> = [&mut self.delete, &mut self.edit, &mut self.sync]
            .into_iter()
            .filter(|widget| widget.icon.state.visible)
            .collect();

        let position = position.translate(vec2(context.layout_size, -position.height()));
        let size = vec2(columns.len() as f32, 1.0) * 2.0 * context.layout_size;
        let position = position.align_aabb(size, vec2(0.0, 1.0));

        self.state.update(position, context);

        if !self.window.show.time.is_max() {
            return;
        }

        let positions = position.split_columns(columns.len());
        for (widget, pos) in columns.iter_mut().zip(positions) {
            widget.update(pos, context);
        }

        context.update_focus(self.state.hovered);
    }
}
