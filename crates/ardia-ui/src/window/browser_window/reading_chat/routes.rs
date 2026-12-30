pub(super) struct Route {
    pub title: &'static str,
    minutes: u16,
    pub quote: &'static str,
}

pub(super) const ROUTES: [Route; 3] = [
    Route {
        title: "Вдоль реки",
        minutes: 130,
        quote: "Путь до приюта вдоль реки займёт 2 ч 10 мин.",
    },
    Route {
        title: "Через перевал",
        minutes: 220,
        quote: "Подъём на перевал займёт 3 ч 40 мин.",
    },
    Route {
        title: "По лесной тропе",
        minutes: 165,
        quote: "По лесной тропе до приюта идти 2 ч 45 мин.",
    },
];

pub(super) const QUESTION: &str = "Какой маршрут короче по времени?";
pub(super) type Selection = [bool; ROUTES.len()];

pub(super) struct Turn {
    pub question: String,
    pub answer: String,
    pub sources: Vec<usize>,
}

fn duration(minutes: u16) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} мин"),
        (h, 0) => format!("{h} ч"),
        (h, m) => format!("{h} ч {m} мин"),
    }
}

impl Turn {
    pub fn compare(question: &str, selected: Selection) -> Option<Self> {
        let question = question.trim();
        if question.is_empty() {
            return None;
        }
        let mut sources: Vec<_> = (0..ROUTES.len()).filter(|&i| selected[i]).collect();
        sources.sort_by_key(|&i| ROUTES[i].minutes);
        let (&first, others) = sources.split_first()?;
        let route = &ROUTES[first];
        let mut answer = format!("{} — {}.", route.title, duration(route.minutes));
        for &index in others {
            let other = &ROUTES[index];
            answer.push_str(&format!(
                " {} — {}, на {} дольше.",
                other.title,
                duration(other.minutes),
                duration(other.minutes - route.minutes)
            ));
        }
        Some(Self {
            question: question.into(),
            answer,
            sources,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_only_attached_routes_in_order_of_duration() {
        for bits in 0..8 {
            let selected = std::array::from_fn(|i| bits & (1 << i) != 0);
            let turn = Turn::compare(QUESTION, selected);
            if bits == 0 {
                assert!(turn.is_none());
                continue;
            }
            let turn = turn.unwrap();
            assert_eq!(
                turn.sources,
                [0, 2, 1]
                    .into_iter()
                    .filter(|&i| selected[i])
                    .collect::<Vec<_>>()
            );
            for (i, route) in ROUTES.iter().enumerate() {
                assert_eq!(turn.answer.contains(route.title), selected[i]);
                assert!(route.quote.contains(&duration(route.minutes)));
            }
        }
        let pair = Turn::compare(QUESTION, [true, true, false]).unwrap();
        assert!(pair.answer.contains("на 1 ч 30 мин дольше"));
        assert!(Turn::compare(" \n ", [true; 3]).is_none());
    }
}
