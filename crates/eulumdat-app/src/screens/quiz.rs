//! The lighting quiz (the web's own quiz app as a shared screen): 175
//! questions on photometry and lighting design in eight languages
//! (`eulumdat-quiz`), chosen by category and level, one at a time with the
//! diagram it is about, the answer explained, the score by category and
//! level at the end.

use std::sync::OnceLock;

use eulumdat::diagram::{CartesianDiagram, HeatmapDiagram, PolarDiagram};
use eulumdat::Eulumdat;
use eulumdat_quiz::i18n::QuizLocale;
use eulumdat_quiz::{
    AnswerResult, Category, Difficulty, Question, QuizBank, QuizConfig, QuizScore, QuizSession,
};

use crate::screens::luminaire::SAMPLES;
use crate::ui::{key_of, Column, Env, LinkPairs, Opt, Resource, Row, Screen, Tone, Ui};

/// The number of questions asked unless the user says otherwise.
const DEFAULT_COUNT: u32 = 10;

/// What the quiz shows.
#[derive(Clone, Debug, Default)]
enum Phase {
    /// Categories, level and number chosen.
    #[default]
    Setup,
    /// A question (and, once answered, what was right).
    Asking,
    /// The score.
    Done,
}

/// The quiz's state.
#[derive(Clone)]
pub struct Quiz {
    phase: Phase,
    /// The categories asked about (all when empty).
    pub categories: Vec<Category>,
    pub difficulty: Option<Difficulty>,
    pub count: u32,
    pub session: Option<QuizSession>,
    /// The question shown and, once answered, its result and the choice.
    pub shown: Option<Question>,
    pub answered: Option<(AnswerResult, u8)>,
}

impl Default for Quiz {
    fn default() -> Self {
        Self {
            phase: Phase::Setup,
            categories: Category::all(),
            difficulty: None,
            count: DEFAULT_COUNT,
            session: None,
            shown: None,
            answered: None,
        }
    }
}

/// The quiz's texts in a language (read once each).
fn locale(lang: &str) -> &'static QuizLocale {
    static LOCALES: OnceLock<std::sync::Mutex<Vec<(String, &'static QuizLocale)>>> =
        OnceLock::new();
    let mut all = LOCALES.get_or_init(Default::default).lock().unwrap();
    if let Some((_, l)) = all.iter().find(|(code, _)| code == lang) {
        return l;
    }
    let l: &'static QuizLocale = Box::leak(Box::new(QuizLocale::for_code(lang)));
    all.push((lang.to_string(), l));
    l
}

/// The sample luminaires the diagrams are drawn of.
fn sample_ldt(id: &str) -> &'static Eulumdat {
    static LDTS: OnceLock<Vec<(&'static str, Eulumdat)>> = OnceLock::new();
    let all = LDTS.get_or_init(|| {
        ["fluorescent-luminaire", "road-luminaire", "projector"]
            .into_iter()
            .filter_map(|id| {
                let text = SAMPLES.iter().find(|s| s.0 == id)?.3;
                Some((id, Eulumdat::parse(text).ok()?))
            })
            .collect()
    });
    &all.iter().find(|(i, _)| *i == id).expect("a sample").1
}

/// The diagrams a question is about: (label, SVG, width, height). As the
/// web's quiz: the fluorescent's polar and Cartesian for coordinates, a
/// symmetric and an asymmetric one for symmetry, and per question for
/// reading diagrams; none for questions on formulas.
fn diagrams(q: &Question, env: &Env, l: &QuizLocale) -> Vec<(String, String, f64, f64)> {
    let theme = crate::screens::svg_theme(env);
    let fluorescent = || sample_ldt("fluorescent-luminaire");
    let polar = |ldt: &Eulumdat, size: f64, label: &str| {
        (
            label.to_string(),
            PolarDiagram::from_eulumdat(ldt).to_svg(size, size, &theme),
            size,
            size,
        )
    };
    let pair = || {
        vec![
            polar(fluorescent(), 250.0, &l.ui.symmetric),
            polar(sample_ldt("road-luminaire"), 250.0, &l.ui.asymmetric),
        ]
    };
    let heatmap = || {
        let label = l.ui.heatmap.as_deref().unwrap_or("Heatmap");
        vec![(
            label.to_string(),
            HeatmapDiagram::from_eulumdat(fluorescent(), 400.0, 300.0).to_svg(400.0, 300.0, &theme),
            400.0,
            300.0,
        )]
    };
    match q.category {
        Category::CoordinateSystems => vec![
            polar(fluorescent(), 280.0, &l.ui.polar_diagram),
            (
                l.ui.cartesian_diagram.clone(),
                CartesianDiagram::from_eulumdat(fluorescent(), 280.0, 200.0, 4)
                    .to_svg(280.0, 200.0, &theme),
                280.0,
                200.0,
            ),
        ],
        Category::Symmetry => pair(),
        Category::DiagramReading => match q.id {
            17001..=17004 | 17009 | 17010 => {
                vec![polar(fluorescent(), 300.0, &l.ui.polar_diagram)]
            }
            // a hypothetical single-curve luminaire: no picture
            17005 => Vec::new(),
            17006 | 17012 => pair(),
            17007 => vec![polar(sample_ldt("road-luminaire"), 300.0, &l.ui.asymmetric)],
            17008 | 17011 => vec![polar(
                sample_ldt("projector"),
                300.0,
                &l.ui.projector_narrow,
            )],
            17013..=17020 => heatmap(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// A category's key as a choice's key, and back.
fn category_of(key: &str) -> Option<Category> {
    Category::all().into_iter().find(|c| c.key() == key)
}

fn difficulty_of(key: &str) -> Option<Difficulty> {
    [
        Difficulty::Beginner,
        Difficulty::Intermediate,
        Difficulty::Expert,
    ]
    .into_iter()
    .find(|d| d.key() == key)
}

impl Quiz {
    /// The questions the choice gives.
    fn available(&self) -> usize {
        QuizSession::new(QuizConfig {
            categories: self.categories.clone(),
            difficulty: self.difficulty,
            num_questions: 0,
            shuffle: false,
            seed: None,
        })
        .questions
        .len()
    }

    fn start(&mut self) {
        let session = QuizSession::new(QuizConfig {
            categories: self.categories.clone(),
            difficulty: self.difficulty,
            num_questions: self.count,
            shuffle: true,
            seed: Some(crate::projects::now() as u64 | 1),
        });
        self.shown = session.current_question();
        self.session = Some(session);
        self.answered = None;
        self.phase = Phase::Asking;
    }

    fn answer(&mut self, choice: u8) {
        let (Some(session), None) = (self.session.as_mut(), &self.answered) else {
            return;
        };
        if session.is_finished() {
            return;
        }
        let result = session.answer(choice);
        self.answered = Some((result, choice));
    }

    /// The next question, or the score after the last.
    fn next(&mut self) {
        let Some(session) = &self.session else {
            return;
        };
        self.answered = None;
        if session.is_finished() {
            self.shown = None;
            self.phase = Phase::Done;
        } else {
            self.shown = session.current_question();
        }
    }

    fn skip(&mut self) {
        if let Some(session) = self.session.as_mut() {
            session.skip();
        }
        self.next();
    }

    fn score(&self) -> QuizScore {
        self.session
            .as_ref()
            .map(QuizSession::score)
            .unwrap_or_default()
    }
}

impl Screen for Quiz {
    const ROUTE: &'static str = "quiz";

    fn open(_env: &Env, link: &LinkPairs) -> Self {
        let mut quiz = Self::default();
        let get = |k: &str| {
            link.iter()
                .find(|(key, _)| key == k)
                .map(|(_, v)| v.as_str())
        };
        if let Some(cats) = get("categories") {
            let chosen: Vec<Category> = cats.split(',').filter_map(category_of).collect();
            if !chosen.is_empty() {
                quiz.categories = chosen;
            }
        }
        quiz.difficulty = get("level").and_then(difficulty_of);
        if let Some(n) = get("n").and_then(|n| n.parse().ok()) {
            quiz.count = n;
        }
        quiz
    }

    fn view(&self, ui: &mut Ui<'_, Self>) {
        let env = ui.env();
        let l = locale(&env.lang);
        ui.screen().title(&l.ui.title);
        match self.phase {
            Phase::Setup => self.setup(ui, l),
            Phase::Asking => self.asking(ui, env, l),
            Phase::Done => self.done(ui, l),
        }
    }
}

impl Quiz {
    fn setup(&self, ui: &mut Ui<'_, Self>, l: &QuizLocale) {
        ui.hint(QuizLocale::format(
            &l.ui.questions_across,
            &[&QuizBank::total_count(), &Category::all().len()],
        ))
        .id("intro");
        ui.heading(&l.ui.configure).id("configure");
        let counts = QuizBank::categories();
        let options: Vec<Opt> = Category::all()
            .into_iter()
            .map(|c| {
                let n = counts.iter().find(|x| x.0 == c).map_or(0, |x| x.1);
                Opt::new(c.key(), format!("{} ({n})", l.category_label(&c)))
            })
            .collect();
        let chosen: Vec<String> = self
            .categories
            .iter()
            .map(|c| c.key().to_string())
            .collect();
        ui.choice_multi("categories", &l.ui.categories, chosen, options)
            .chips()
            .on_change_multi(|m, keys, _| {
                m.categories = keys.iter().filter_map(|k| category_of(k)).collect();
            });
        ui.row(|ui| {
            ui.button("all", &l.ui.select_all)
                .on_press(|m, _| m.categories = Category::all());
            ui.button("none", &l.ui.select_none)
                .on_press(|m, _| m.categories.clear());
        })
        .id("pick");
        ui.choice(
            "level",
            &l.ui.difficulty,
            self.difficulty.map_or("all", |d| d.key()),
            vec![
                Opt::new("all", &l.ui.all_levels),
                Opt::new(Difficulty::Beginner.key(), &l.ui.beginner),
                Opt::new(Difficulty::Intermediate.key(), &l.ui.intermediate),
                Opt::new(Difficulty::Expert.key(), &l.ui.expert),
            ],
        )
        .segmented()
        .on_change(|m, key, _| m.difficulty = difficulty_of(key));
        let available = self.available();
        ui.slider(
            "count",
            &l.ui.num_questions,
            f64::from(self.count),
            1.0..=50.0,
        )
        .step(1.0)
        .on_change(|m, v, _| m.count = v.round() as u32);
        ui.hint(QuizLocale::format(&l.ui.questions_available, &[&available]))
            .id("available")
            .fact("available", available);
        ui.button("start", &l.ui.start_quiz)
            .primary()
            .enabled(available > 0 && !self.categories.is_empty())
            .hook("quiz-start")
            .on_press(|m, _| m.start());
    }

    fn asking(&self, ui: &mut Ui<'_, Self>, env: &Env, l: &QuizLocale) {
        let (Some(session), Some(q)) = (&self.session, &self.shown) else {
            return;
        };
        let total = session.questions.len();
        // (answering moves the session on: the question shown is the one before)
        let index = session.current_index - usize::from(self.answered.is_some());
        let score = session.score();
        ui.row(|ui| {
            ui.label(QuizLocale::format(
                &l.ui.question_of,
                &[&(index + 1), &total],
            ))
            .id("position");
            ui.label(QuizLocale::format(
                &l.ui.correct_count,
                &[&score.correct, &score.wrong],
            ))
            .id("correct_count")
            .tone(Tone::Good);
        })
        .wrap()
        .id("bar");
        ui.progress("progress", "")
            .fraction((index + 1) as f32 / total.max(1) as f32);
        ui.row(|ui| {
            ui.label(l.category_label(&q.category).to_string())
                .id("category")
                .tone(Tone::Accent);
            ui.label(l.difficulty_label(&q.difficulty).to_string())
                .id("difficulty")
                .tone(Tone::Muted);
        })
        .id("meta");
        let translated = l.question(q.id);
        let text = translated.map_or(q.text.as_str(), |t| t.text.as_str());
        let options = translated.map_or(&q.options, |t| &t.options);
        ui.heading(text).id("question").fact("id", q.id);
        for (i, (label, svg, w, h)) in diagrams(q, env, l).into_iter().enumerate() {
            ui.hint(label).id(&format!("diagram{i}_label"));
            let key = key_of(&(q.id, i, env.dark));
            // (at its own size, not the window's width)
            ui.svg(&format!("diagram{i}"), (w, h), key, move |_, _| {
                Resource::svg(svg.clone())
            })
            .height(h as f32);
        }
        // the options: A, B, C …; once answered, the right one and the
        // chosen one marked
        ui.column(|ui| {
            for (i, option) in options.iter().enumerate() {
                let letter = (b'A' + i as u8) as char;
                let i = i as u8;
                // (marked in the text too: not every renderer colours a
                // button that cannot be pressed)
                let (tone, mark) = match &self.answered {
                    Some((r, _)) if r.correct_index == i => (Tone::Good, "  ✓"),
                    Some((r, chosen)) if *chosen == i && !r.is_correct => (Tone::Error, "  ✗"),
                    _ => (Tone::Normal, ""),
                };
                ui.button(&format!("o{i}"), format!("{letter}  {option}{mark}"))
                    .enabled(self.answered.is_none())
                    .tone(tone)
                    .hook("quiz-option")
                    .on_press(move |m, _| m.answer(i));
            }
        })
        .id("options");
        match &self.answered {
            None => {
                ui.button("skip", &l.ui.skip).on_press(|m, _| m.skip());
            }
            Some((result, _)) => {
                let explanation =
                    translated.map_or(result.explanation.as_str(), |t| t.explanation.as_str());
                let verdict = if result.is_correct {
                    &l.ui.correct
                } else {
                    &l.ui.wrong
                };
                ui.notice("feedback", format!("{verdict} — {explanation}"))
                    .tone(if result.is_correct {
                        Tone::Good
                    } else {
                        Tone::Error
                    })
                    .fact("correct", result.is_correct);
                if let Some(reference) = &result.reference {
                    let said = l.ui.reference.trim_end().trim_end_matches(':');
                    ui.hint(format!("{said}: {reference}")).id("reference");
                }
                let last = session.is_finished();
                ui.button(
                    "next",
                    if last {
                        &l.ui.see_results
                    } else {
                        &l.ui.next_question
                    },
                )
                .primary()
                .hook("quiz-next")
                .on_press(|m, _| m.next());
            }
        }
    }

    fn done(&self, ui: &mut Ui<'_, Self>, l: &QuizLocale) {
        let score = self.score();
        let pct = score.percentage();
        let message = if pct >= 90.0 {
            &l.ui.excellent
        } else if pct >= 70.0 {
            &l.ui.good_job
        } else if pct >= 50.0 {
            &l.ui.keep_learning
        } else {
            &l.ui.try_again
        };
        ui.value("score", "", format!("{pct:.0} %"))
            .big()
            .fact("correct", score.correct)
            .fact("total", score.total);
        ui.heading(message.as_str()).id("message");
        ui.hint(QuizLocale::format(
            &l.ui.score_detail,
            &[&score.correct, &score.wrong, &score.skipped],
        ))
        .id("detail");
        let table = |rows: Vec<(String, u32, u32)>| -> Vec<Row> {
            rows.into_iter()
                .enumerate()
                .map(|(i, (name, correct, total))| {
                    Row::new(format!("r{i}"), vec![name, format!("{correct} / {total}")])
                })
                .collect()
        };
        let columns = || vec![Column::new("name", ""), Column::new("score", "").end()];
        ui.heading(&l.ui.by_category).id("by_category_title");
        ui.table(
            "by_category",
            columns(),
            table(
                score
                    .by_category
                    .iter()
                    .map(|c| {
                        (
                            l.category_label(&c.category).to_string(),
                            c.correct,
                            c.total,
                        )
                    })
                    .collect(),
            ),
        );
        ui.heading(&l.ui.by_difficulty).id("by_difficulty_title");
        ui.table(
            "by_difficulty",
            columns(),
            table(
                score
                    .by_difficulty
                    .iter()
                    .map(|d| {
                        (
                            l.difficulty_label(&d.difficulty).to_string(),
                            d.correct,
                            d.total,
                        )
                    })
                    .collect(),
            ),
        );
        ui.button("again", &l.ui.try_again_btn)
            .primary()
            .hook("quiz-again")
            .on_press(|m, _| {
                m.phase = Phase::Setup;
                m.session = None;
                m.shown = None;
                m.answered = None;
            });
    }
}

#[cfg(test)]
mod tests;
