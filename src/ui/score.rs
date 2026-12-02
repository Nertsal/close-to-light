use super::*;

use crate::{prelude::Assets, ui::layout::AreaOps};

use ctl_local::SavedScore;

pub struct ScoreWidget {
    pub state: WidgetState,
    pub assets: Rc<Assets>,
    pub window: UiWindow<()>,
    pub id: Option<ScoreId>,
    pub saved_score: SavedScore,
    pub music_name: TextWidget,
    pub difficulty_name: TextWidget,
    pub modifiers: Vec<IconWidget>,
    pub score_text: TextWidget,
    pub score_value: TextWidget,
    pub score_grade: ScoreGrade,
    pub grade_text: TextWidget,
    pub grade_back: WidgetState,
    pub grade: IconWidget,
    pub completion: TextWidget,
    pub accuracy_bar: WidgetState,
    pub accuracy_value: TextWidget,
    pub accuracy_text: TextWidget,
    pub precision_bar: WidgetState,
    pub precision_value: TextWidget,
    pub precision_text: TextWidget,
}

impl ScoreWidget {
    pub fn new(assets: &Rc<Assets>) -> Self {
        Self {
            state: WidgetState::new(),
            assets: assets.clone(),
            window: UiWindow::new((), 0.3).reload_skip(),
            id: None,
            saved_score: SavedScore::default(),
            music_name: TextWidget::new("<Music Title>"),
            difficulty_name: TextWidget::new("<Difficulty>"),
            modifiers: vec![],
            score_text: TextWidget::new("Score").aligned(vec2(0.0, 0.5)),
            score_value: TextWidget::new("XXXXX").aligned(vec2(0.5, 0.5)),
            score_grade: ScoreGrade::F,
            grade_text: TextWidget::new("Grade").aligned(vec2(0.0, 0.5)),
            grade_back: WidgetState::new(),
            grade: IconWidget::new(assets.atlas.grade_f()).with_pixel_scale(2.0),
            completion: TextWidget::new("Completion: 100%").aligned(vec2(0.5, 1.0)),
            accuracy_bar: WidgetState::new(),
            accuracy_value: TextWidget::new("100.00%"),
            accuracy_text: TextWidget::new("Rhythm"),
            precision_bar: WidgetState::new(),
            precision_value: TextWidget::new("99.99%"),
            precision_text: TextWidget::new("Precision"),
        }
    }

    pub fn update_state(
        &mut self,
        id: Option<ScoreId>,
        score: SavedScore,
        music: &MusicInfo,
        level: &LevelInfo,
        practice: bool,
    ) {
        self.id = id;
        self.saved_score = score.clone();
        self.music_name.text = music.name.clone();
        self.difficulty_name.text = level.name.clone();
        self.modifiers = score
            .meta
            .category
            .mods
            .iter()
            .filter_map(|modifier| {
                let mut icon = IconWidget::new(self.assets.get_modifier(modifier)?);
                icon.color = ThemeColor::Danger;
                Some(icon)
            })
            .collect();
        self.score_value.text = format!("{}", score.score).into();
        self.score_grade = score.meta.score.calculate_grade(score.meta.completion);
        self.grade.texture = self.assets.get_grade(self.score_grade);

        if practice {
            self.completion.show();
            self.completion.text = "Practice".into();
        } else {
            let completion = (score.meta.completion.as_f32() * 100.0).floor() as isize;
            if completion < 100 {
                self.completion.show();
                self.completion.text = format!("Completion: {}%", completion).into();
            } else {
                self.completion.hide();
            }
        }

        self.accuracy_value.text = format!(
            "{:.2}%",
            score.meta.score.calculated.accuracy.as_f32() * 100.0
        )
        .into();
        self.precision_value.text = format!(
            "{:.2}%",
            score.meta.score.calculated.precision.as_f32() * 100.0
        )
        .into();
    }
}

impl WidgetOld for ScoreWidget {
    fn state_mut(&mut self) -> &mut WidgetState {
        &mut self.state
    }

    fn update(&mut self, position: Aabb2<f32>, context: &mut UiContext) {
        self.state.update(position, context);
        self.window.update(context.delta_time);

        let theme = context.theme();
        let main = position;

        let mut main = main.extend_symmetric(-vec2(1.0, 1.0) * context.layout_size);

        let music_name = main.cut_top(context.font_size * 1.2);
        self.music_name.update(music_name, &context.scale_font(1.1)); // TODO: better

        let diff = main.cut_top(context.font_size * 1.0);
        self.difficulty_name.update(diff, context);
        self.difficulty_name.options.color = theme.highlight;

        main.cut_top(context.font_size * 0.1);

        let mods_row = main.cut_top(context.font_size * 1.0);
        let mods = mods_row.stack_aligned(
            vec2(mods_row.height(), 0.0),
            self.modifiers.len(),
            vec2(0.5, 0.5),
        );
        for (modifier, pos) in self.modifiers.iter_mut().zip(mods) {
            modifier.update(pos, context);
        }

        let mut grade = main.cut_top(context.font_size * 2.0);
        self.grade_back.update(grade, context);
        let mut score = grade
            .split_right(0.5)
            .with_width(context.layout_size * 4.5, 0.0);
        score.cut_left(context.layout_size * 0.5);
        // self.score_text.update(score, &context.scale_font(1.2));
        self.score_value.update(score, &context.scale_font(1.2));
        self.score_value.options.color = theme.dark;

        // let mut grade = main
        //     .cut_top(context.font_size * 2.0)
        //     .extend_symmetric(vec2(-context.layout_size * 2.0, 0.0));
        // self.grade_text.update(grade, &context.scale_font(1.2));
        let grade = grade.with_width(context.layout_size * 4.0, 1.0);
        self.grade.update(grade, context);
        self.grade.color = match self.score_grade {
            ScoreGrade::F => ThemeColor::Danger,
            _ => ThemeColor::Highlight,
        };

        let completion = main.cut_top(context.font_size * 1.1);
        self.completion.update(completion, &context.scale_font(0.8));

        let columns = main.split_columns(2);
        let mut acc_col = columns[0];
        let mut prec_col = columns[1];

        let bar_height = context.font_size * 3.0;
        let bar_width = context.font_size * 1.0;
        let acc_bar = acc_col.cut_top(bar_height);
        self.accuracy_bar
            .update(acc_bar.with_width(bar_width, 0.5), context);
        let prec_bar = prec_col.cut_top(bar_height);
        self.precision_bar
            .update(prec_bar.with_width(bar_width, 0.5), context);

        acc_col.cut_top(context.font_size * 0.1);
        self.accuracy_value
            .update(acc_col.cut_top(context.font_size * 1.0), context);
        self.accuracy_text
            .update(acc_col.cut_top(context.font_size * 1.0), context);

        prec_col.cut_top(context.font_size * 0.1);
        self.precision_value
            .update(prec_col.cut_top(context.font_size * 1.0), context);
        self.precision_text
            .update(prec_col.cut_top(context.font_size * 1.0), context);
    }
}
