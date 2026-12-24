//! How a line sounds before there are recordings of it, and wherever one is missing: as many beats as it has syllables, with
//! the tune of the sentence and no words. Who, how upset, whether it is a question and where it was cut off can be heard.

use crate::facts::Who;
use crate::rules::Reading;
use crate::talk::{Line, RATE};
use gem_core::rng::{Rng, hash};

/// One syllable: when, and how high, as a note.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat { pub at: f64, pub note: f32 }

/// Where a voice lies.
pub fn home(who: Who) -> f32 { match who { Who::Nine => 43., Who::Four => 50., Who::Shopkeeper => 46., Who::Orra => 55., Who::Pell => 57., Who::Courier => 53. } }

/// Letters at which a syllable begins: a vowel after something that is none, but for a last silent `e`.
fn syllables(word: &[char]) -> Vec<usize> {
    let vowel = |c: char| "aeiouyAEIOUY".contains(c);
    let mut at: Vec<usize> = (0..word.len()).filter(|&i| vowel(word[i]) && (i == 0 || !vowel(word[i - 1]))).collect();
    let letters = word.iter().rposition(|c| c.is_alphabetic()).map_or(0, |i| i + 1);
    if at.len() > 1 && at.last() == Some(&(letters - 1)) && word[letters - 1] == 'e' { at.pop(); }
    if at.is_empty() && letters > 0 { at.push(0); }
    at
}

/// All of a line. What was cut off is as long as it got.
pub fn beats(l: &Line) -> Vec<Beat> {
    let text: Vec<char> = l.text.chars().collect();
    let mut dice = Rng::new(hash(&l.text));
    let raised = if l.reading == Reading::Raised { 4. } else { 0. };
    let (mut out, mut from) = (vec![], 0);
    // Sentence by sentence, each with a tune of its own.
    while from < text.len() {
        let to = (from..text.len()).find(|&i| matches!(text[i], '.' | '?' | '!' | '\u{2014}')).map_or(text.len(), |i| i + 1);
        let (ends, mut at) = (text[to - 1], vec![]);
        let mut i = from;
        while i < to {
            let end = (i..to).find(|&k| text[k] == ' ').unwrap_or(to);
            at.extend(syllables(&text[i..end]).into_iter().enumerate().map(|(k, s)| (i + s, k == 0)));
            i = end + 1;
        }
        let n = at.len();
        for (k, (i, first)) in at.into_iter().enumerate() {
            let along = k as f32 / n.max(2) as f32;
            let last = if k + 1 < n { 0. } else { match ends { '?' => 5., '!' => 1., '.' => -3., _ => 0. } };
            let note = home(l.who) + raised + 1.5 - 3. * along + if first { 1.2 } else { 0. } + last + dice.between(-0.6, 0.6);
            out.push(Beat { at: l.at + 0.12 + i as f64 / RATE, note });
        }
        from = to;
    }
    out.retain(|b| b.at < l.end);
    out
}
