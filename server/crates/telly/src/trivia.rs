//! Quiz questions for the trivia game, in English and Indonesian. The relay writes them ahead of time and they wait
//! in a file, so a game never waits. Only a topic from TOPICS is sent.
use crate::say;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const TOPICS: [&str; 12] = [
    "films", "music", "world geography", "food and drink", "science", "sport", "Indonesia", "animals", "world history",
    "technology", "space", "famous books and stories",
];
/// Per request: more would not fit in the relay's time limit.
const BATCH: usize = 5;
/// Fewer than this left starts a refill.
const LOW: usize = 30;
/// Question texts remembered, so the same one is not stored again.
const SEEN: usize = 500;

#[derive(Serialize, Deserialize, Clone)]
pub struct Text {
    q: String,
    options: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Question {
    en: Text,
    id: Text,
    answer: usize,
}

impl Question {
    /// The relay is not trusted: anything that would not fit the screen is dropped.
    fn is_good(&self) -> bool {
        let text = |t: &Text| {
            let fits = |s: &str, max: usize| !s.trim().is_empty() && s.chars().count() <= max;
            let mut options = t.options.clone();
            options.sort();
            options.dedup();
            fits(&t.q, 140) && options.len() == 4 && options.iter().all(|o| fits(o, 40))
        };
        self.answer < 4 && text(&self.en) && text(&self.id)
    }
}

#[derive(Serialize, Deserialize, Default)]
pub struct Store {
    ready: Vec<Question>,
    seen: Vec<String>,
    topic: usize,
}

impl Store {
    pub fn load(path: &str) -> Self {
        std::fs::read(path).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &str) {
        let new = format!("{path}.new");
        let written = std::fs::write(&new, json!(self).to_string()).and_then(|()| std::fs::rename(&new, path));
        if let Err(e) = written {
            eprintln!("{path}: {e}");
        }
    }

    pub fn take(&mut self, count: usize) -> Vec<Question> {
        self.ready.drain(..count.min(self.ready.len())).collect()
    }

    pub fn is_low(&self) -> bool {
        self.ready.len() < LOW
    }

    pub fn next_topic(&mut self) -> &'static str {
        self.topic = (self.topic + 1) % TOPICS.len();
        TOPICS[self.topic]
    }

    pub fn add(&mut self, questions: Vec<Question>) {
        for question in questions {
            let text = question.en.q.to_lowercase();
            if !self.seen.contains(&text) {
                self.seen.push(text);
                self.ready.push(question);
            }
        }
        let extra = self.seen.len().saturating_sub(SEEN);
        self.seen.drain(..extra);
    }
}

fn questions(content: &str) -> Option<Vec<Question>> {
    // Models wrap JSON in code fences or a sentence, so take the outermost brackets.
    let list = content.get(content.find('[')?..=content.rfind(']')?)?;
    let list: Vec<Value> = serde_json::from_str(list).ok()?;
    let good: Vec<Question> = list.into_iter().filter_map(|q| serde_json::from_value(q).ok()).filter(Question::is_good).collect();
    (!good.is_empty()).then_some(good)
}

pub async fn write(url: &str, key: &str, model: &str, topic: &str) -> Result<Vec<Question>, String> {
    let prompt = format!(
        "Write {BATCH} fun multiple-choice trivia questions about {topic} for two friends at home. Mix easy and medium. \
         Only use well-known facts that do not change over time, with exactly one correct option. Give each in English and in natural Indonesian. \
         Question at most 110 characters, options at most 30. Reply with a JSON array and nothing else: \
         [{{\"en\":{{\"q\":\"...\",\"options\":[\"\",\"\",\"\",\"\"]}},\"id\":{{\"q\":\"...\",\"options\":[\"\",\"\",\"\",\"\"]}},\"answer\":0}}] \
         where answer is the index of the correct option and both languages list the options in the same order."
    );
    let body = json!({"model": model, "messages": [{"role": "user", "content": prompt}], "temperature": 1, "max_tokens": 4000});
    let message = say::complete(url, key, &body, 90).await?;
    questions(message["content"].as_str().ok_or("reply had no text")?).ok_or_else(|| "no usable questions in the reply".into())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn sample(q: &str) -> Value {
        json!({"en": {"q": q, "options": ["a", "b", "c", "d"]}, "id": {"q": q, "options": ["a", "b", "c", "d"]}, "answer": 2})
    }

    #[test]
    fn keeps_only_questions_that_fit() {
        let mut five_options = sample("x");
        five_options["en"]["options"] = json!(["a", "b", "c", "d", "e"]);
        let mut twice = sample("x");
        twice["id"]["options"] = json!(["a", "a", "c", "d"]);
        let mut no_such_answer = sample("x");
        no_such_answer["answer"] = json!(4);
        let list = json!([sample("ok?"), five_options, twice, no_such_answer, sample(&"x".repeat(200)), "junk"]);
        let good = questions(&format!("Sure!\n```json\n{list}\n```")).unwrap();
        assert_eq!(good.len(), 1);
        assert!(questions("no").is_none() && questions("][").is_none() && questions("[]").is_none());
        let mut store = Store::default();
        store.add(good.clone());
        store.add(good);
        assert_eq!((store.take(10).len(), store.take(10).len()), (1, 0));
    }
}
