//! The quiz: chosen, asked with its diagrams, answered, explained, scored;
//! in every language; reached from the Help page's link.

use super::*;
use crate::ui::{EventKind, Session, UiEvent, Value};

fn press(s: &mut Session<Quiz>, node: &str) {
    s.dispatch(UiEvent::press(node));
}

#[test]
fn a_quiz_from_start_to_score() {
    let mut s = Session::<Quiz>::open(Env::new("en"), &Vec::new());
    assert!(
        s.table().problems().is_empty(),
        "{:?}",
        s.table().problems()
    );
    let all = s.table().get("available").unwrap().facts["available"].clone();
    assert_eq!(all, QuizBank::total_count().to_string());
    // only the coordinate systems, three questions
    s.dispatch(UiEvent::change(
        "categories",
        Value::List(vec![Category::CoordinateSystems.key().to_string()]),
    ));
    s.dispatch(UiEvent::change("count", Value::Num(3.0)));
    assert!(s.table().get("available").unwrap().facts["available"] != all);
    press(&mut s, "start");
    // a question with the polar and the Cartesian diagram of its topic
    assert!(s.table().get("question").is_some());
    assert!(s.table().get("diagram0").is_some() && s.table().get("diagram1").is_some());
    for _ in 0..3 {
        let q = s.model().shown.clone().unwrap();
        let right = q.correct_index;
        // the right answer: said so and explained
        press(&mut s, &format!("o{right}"));
        let feedback = s.table().get("feedback").expect("explained");
        assert_eq!(feedback.facts["correct"], "true");
        // (the options cannot be pressed again)
        assert!(!s.table().get("o0").unwrap().enabled);
        press(&mut s, "next");
    }
    // all three right
    let score = s.table().get("score").expect("scored");
    assert_eq!(
        (
            score.facts["correct"].as_str(),
            score.facts["total"].as_str()
        ),
        ("3", "3")
    );
    assert!(s.table().get("by_category").is_some());
    press(&mut s, "again");
    assert!(s.table().get("start").is_some());
    assert!(
        s.table().problems().is_empty(),
        "{:?}",
        s.table().problems()
    );
}

#[test]
fn a_wrong_answer_and_a_skip() {
    let mut s = Session::<Quiz>::open(Env::new("de"), &vec![("n".to_string(), "2".to_string())]);
    press(&mut s, "start");
    let right = s.model().shown.as_ref().unwrap().correct_index;
    let wrong = (right + 1) % 2;
    press(&mut s, &format!("o{wrong}"));
    // (it failed once, not again in 600 runs: say all there is if it does)
    let feedback = s.table().get("feedback").unwrap_or_else(|| {
        let ids: Vec<&str> = s.table().nodes.iter().map(|n| n.id.as_str()).collect();
        panic!(
            "no feedback after o{wrong} (right: {right}); question {:?}; answered {:?}; nodes {ids:?}",
            s.model().shown.as_ref().map(|q| q.id),
            s.model().answered.as_ref().map(|(r, c)| (r.is_correct, *c)),
        )
    });
    assert_eq!(feedback.facts["correct"], "false");
    press(&mut s, "next");
    press(&mut s, "skip");
    let score = s.model().score();
    assert_eq!((score.correct, score.wrong, score.skipped), (0, 1, 1));
}

#[test]
fn every_language_asks() {
    for lang in ["en", "de", "fr", "es", "it", "ru", "pt-BR", "zh"] {
        let mut s = Session::<Quiz>::open(Env::new(lang), &Vec::new());
        press(&mut s, "start");
        assert!(s.table().get("question").is_some(), "{lang}");
        assert!(
            s.table().problems().is_empty(),
            "{lang}: {:?}",
            s.table().problems()
        );
    }
}

#[test]
fn the_help_pages_link_opens_it() {
    assert!(matches!(
        crate::links::target("app/quiz.html"),
        crate::links::Target::Screen { route, .. } if route == "quiz"
    ));
    // (the categories of a link)
    let s = Session::<Quiz>::open(
        Env::new("en"),
        &vec![("categories".to_string(), "symmetry".to_string())],
    );
    assert_eq!(s.model().categories, vec![Category::Symmetry]);
    let _ = EventKind::Press {
        item: String::new(),
    };
}
