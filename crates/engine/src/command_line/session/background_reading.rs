use std::io;
use std::thread;
use std::time::Instant;

use crossbeam_channel::{Receiver, Sender, unbounded};

#[derive(Debug)]
pub struct Numbered<Content> {
    number: u64,
    pub content: Content,
}

pub struct BackgroundReader<Question, Answer> {
    questions: Sender<Numbered<Question>>,
    answers: Receiver<Numbered<Answer>>,
    last_asked: u64,
    last_answered: u64,
}

impl<Question: Send + 'static, Answer: Send + 'static> BackgroundReader<Question, Answer> {
    pub fn start(
        name: &str,
        read: impl Fn(Question) -> Answer + Send + 'static,
    ) -> io::Result<Self> {
        let (questions, asked) = unbounded();
        let (send_answer, answers) = unbounded();
        let worker = Worker {
            asked,
            send_answer,
            read,
        };
        thread::Builder::new()
            .name(name.into())
            .spawn(move || worker.run())?;
        Ok(Self {
            questions,
            answers,
            last_asked: 0,
            last_answered: 0,
        })
    }

    pub fn answers(&self) -> Receiver<Numbered<Answer>> {
        self.answers.clone()
    }

    pub fn ask(&mut self, question: Question) {
        self.last_asked += 1;
        let _ = self.questions.send(Numbered {
            number: self.last_asked,
            content: question,
        });
    }

    pub const fn is_waiting(&self) -> bool {
        self.last_answered < self.last_asked
    }

    pub fn answer_before(&mut self, deadline: Instant) -> Option<Answer> {
        let answer = self.answers.recv_deadline(deadline).ok()?;
        Some(self.note(answer))
    }

    pub fn note(&mut self, answer: Numbered<Answer>) -> Answer {
        self.last_answered = answer.number;
        answer.content
    }
}

struct Worker<Question, Answer, Read> {
    asked: Receiver<Numbered<Question>>,
    send_answer: Sender<Numbered<Answer>>,
    read: Read,
}

impl<Question, Answer, Read: Fn(Question) -> Answer> Worker<Question, Answer, Read> {
    fn run(self) {
        while let Some(question) = self.newest_question() {
            let _ = self.send_answer.send(Numbered {
                number: question.number,
                content: (self.read)(question.content),
            });
        }
    }

    fn newest_question(&self) -> Option<Numbered<Question>> {
        let first = self.asked.recv().ok()?;
        Some(self.asked.try_iter().last().unwrap_or(first))
    }
}
