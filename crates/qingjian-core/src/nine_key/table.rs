//! 键码到拼音写法的查表，按键盘从全拼音节表生成。

use std::collections::HashMap;

use super::{INTERJECTIONS, Keypad, Position, interjection};
use crate::parser::{self, INITIALS, MAX_SYLLABLE_LEN, SYLLABLES};
use crate::shuangpin::Layout;

/// 一种键盘的键码 → 写法的三张表，从全拼音节表（可选叠加模糊音补充音节）生成。
pub(crate) struct CodeTable {
    keypad: Keypad,

    /// 双拼编码（十四键小鹤这类）：音节先按方案编成两键、再并键成码；`None` 是全拼并键。
    shuangpin: Option<Layout>,

    /// 码 → 完整音节。
    syllables: HashMap<String, Vec<String>>,

    /// 码 → 音节或音节的前缀（末尾位置用）。
    prefixes: HashMap<String, Vec<String>>,

    /// 码 → 声母（简拼位置用）。
    initials: HashMap<String, Vec<String>>,
}

impl CodeTable {
    pub(super) fn build(keypad: Keypad) -> Self {
        Self::build_with_extra(keypad, &[])
    }

    /// 按键盘与模糊音补充音节构造查表（补充音节用于 `z=zh` 下的 `zuang` 等不在标准音节表里的写法）。
    pub(crate) fn build_with_extra(keypad: Keypad, extra_syllables: &[String]) -> Self {
        let code = |letters: &str| keypad.codes(letters);
        let mut syllables: HashMap<String, Vec<String>> = HashMap::new();
        let mut prefixes: HashMap<String, Vec<String>> = HashMap::new();
        let mut add_syllable = |syllable: &str| {
            let entry = syllables.entry(code(syllable)).or_default();
            if !entry.iter().any(|known| known == syllable) {
                entry.push(syllable.to_owned());
            }
            for end in 1..=syllable.len() {
                let prefix = &syllable[..end];
                let entry = prefixes.entry(code(prefix)).or_default();
                if !entry.iter().any(|known| known == prefix) {
                    entry.push(prefix.to_owned());
                }
            }
        };
        for syllable in SYLLABLES {
            add_syllable(syllable);
        }
        for syllable in extra_syllables {
            add_syllable(syllable);
        }
        let mut initials: HashMap<String, Vec<String>> = HashMap::new();
        for initial in INITIALS {
            initials
                .entry(code(initial))
                .or_default()
                .push((*initial).to_owned());
        }
        Self {
            keypad,
            shuangpin: None,
            syllables,
            prefixes,
            initials,
        }
    }

    /// 双拼并键码表：枚举全部双拼键对、取每对的全部合法音节，再把两键并键成两个码
    /// （如小鹤 `ni` 的 `ni` 键在十四键上是 `BU`，零声母 `ai` 的 `ai` / `ad` 两写法都收）。
    /// 一码的位置读声母（简拼 / 打了一半），两码是完整音节。
    /// 方案里用到 `;` 键的音节没有并键码，跳过（小鹤不用 `;`）。
    pub(crate) fn build_shuangpin(
        keypad: Keypad,
        layout: &Layout,
        extra_syllables: &[String],
    ) -> Self {
        let mut syllables: HashMap<String, Vec<String>> = HashMap::new();
        let mut prefixes: HashMap<String, Vec<String>> = HashMap::new();
        let mut add = |code: String, syllable: &str| {
            let entry = syllables.entry(code.clone()).or_default();
            if !entry.iter().any(|known| known == syllable) {
                entry.push(syllable.to_owned());
            }
            let entry = prefixes.entry(code).or_default();
            if !entry.iter().any(|known| known == syllable) {
                entry.push(syllable.to_owned());
            }
        };
        for first in 'a'..='z' {
            for second in 'a'..='z' {
                let Some(code) = [first, second]
                    .iter()
                    .map(|key| keypad.code_of(*key))
                    .collect::<Option<String>>()
                else {
                    continue;
                };
                for syllable in layout.syllables(first, second) {
                    add(code.clone(), &syllable);
                }
            }
        }
        for syllable in extra_syllables {
            if let Some(keys) = layout.encode(syllable)
                && let Some(code) = keys
                    .iter()
                    .map(|key| keypad.code_of(*key))
                    .collect::<Option<String>>()
            {
                add(code, syllable);
            }
        }
        // 一码读什么：键上每个字母当双拼首键时的声母（或零声母元音），如 `B` 键是 b / n，`U` 键是 sh
        let mut initials: HashMap<String, Vec<String>> = HashMap::new();
        for letter in 'a'..='z' {
            let Some(code) = keypad.code_of(letter) else {
                continue;
            };
            let Some(partial) = layout.partial(letter) else {
                continue;
            };
            let entry = initials.entry(code.to_string()).or_default();
            if !entry.contains(&partial) {
                entry.push(partial);
            }
        }
        for (code, partials) in &initials {
            prefixes.insert(code.clone(), partials.clone());
        }
        Self {
            keypad,
            shuangpin: Some(layout.clone()),
            syllables,
            prefixes,
            initials,
        }
    }

    /// 写法 `text` 与输入段 `span` 对不对得上：全拼时已选定字母逐位对；
    /// 双拼时已选定字母是双拼键、键码是并键码，都按方案编码对（如 `Bi` 对 `ni`、`GC` 对 `hao`）。
    fn fits(&self, span: &str, text: &str) -> bool {
        let Some(layout) = &self.shuangpin else {
            return span
                .bytes()
                .zip(text.bytes())
                .all(|(typed, letter)| !typed.is_ascii_lowercase() || typed == letter);
        };
        if span.len() == 1 {
            // 一码的写法是声母或零声母元音；选定的字母按首键读它
            let typed = span.chars().next().unwrap_or_default();
            return if typed.is_ascii_lowercase() {
                layout.partial(typed).as_deref() == Some(text)
            } else {
                true
            };
        }
        // 两码位置：枚举与输入段对得上的双拼键对（选定字母须相等、键码须同键），
        // 任一对能拼出这个写法就算对上（零声母备选写法如 `ad` 也算）
        let letters = |typed: char| -> Vec<char> {
            if typed.is_ascii_lowercase() {
                vec![typed]
            } else {
                ('a'..='z')
                    .filter(|letter| self.keypad.code_of(*letter) == Some(typed))
                    .collect()
            }
        };
        let mut chars = span.chars();
        let (Some(first_typed), Some(second_typed)) = (chars.next(), chars.next()) else {
            return false;
        };
        letters(first_typed).iter().any(|first| {
            letters(second_typed)
                .iter()
                .any(|second| layout.syllables(*first, *second).iter().any(|s| s == text))
        })
    }

    /// 双拼时整段已选定成一个完整音节（如 pin 后的 `hao`）：自成一个位置，不按码查。
    fn pinned_syllable(&self, span: &str) -> bool {
        self.shuangpin.is_some()
            && span.len() > 1
            && span.bytes().all(|b| b.is_ascii_lowercase())
            && parser::is_syllable(span)
    }

    /// 这段码（键码与已选定字母）对应的全部完整音节（不含未打完前缀与声母）。
    pub(crate) fn complete_syllables(&self, span: &str) -> Vec<String> {
        if span.len() > 1 && interjection(span).is_some() {
            return vec![span.to_owned()];
        }
        if self.pinned_syllable(span) {
            return vec![span.to_owned()];
        }
        let code = self.code(span);
        self.syllables
            .get(&code)
            .into_iter()
            .flatten()
            .filter(|text| self.fits(span, text))
            .cloned()
            .collect()
    }

    /// `span`（键码与已选定字母）能不能当一个位置；`last` 表示它一直到输入末尾，`pinned_here` 表示它从开头或 `'` 后起。
    /// 完整音节优先；末尾按前缀读（打完的音节也算前缀）；中间只有声母能当简拼。
    pub(super) fn position(
        &self,
        span: &str,
        start: usize,
        last: bool,
        pinned_here: bool,
    ) -> Option<Position> {
        let pinned = span.bytes().all(|b| b.is_ascii_lowercase());
        // 拼音列选定的叹词读法（ng / hm / hng）自成一个位置；数字不往这儿切，免得 64 多一种切法
        if pinned_here && span.len() > 1 && interjection(span).is_some() {
            return Some(Position {
                start,
                len: span.len(),
                alternatives: vec![span.to_owned()],
                complete: true,
                prefix: false,
                pinned,
            });
        }
        if self.pinned_syllable(span) {
            return Some(Position {
                start,
                len: span.len(),
                alternatives: vec![span.to_owned()],
                complete: true,
                prefix: false,
                pinned,
            });
        }
        let code = self.code(span);
        let complete: Vec<&str> = self
            .syllables
            .get(&code)
            .into_iter()
            .flatten()
            .map(String::as_str)
            .filter(|text| self.fits(span, text))
            .collect();
        let alternatives: Vec<String> = if last {
            self.prefixes
                .get(&code)
                .into_iter()
                .flatten()
                .filter(|text| self.fits(span, text))
                .cloned()
                .collect()
        } else if !complete.is_empty() {
            complete.iter().map(|text| (*text).to_owned()).collect()
        } else {
            self.initials
                .get(&code)
                .into_iter()
                .flatten()
                .filter(|text| self.fits(span, text))
                .cloned()
                .collect()
        };
        if alternatives.is_empty() {
            return None;
        }
        Some(Position {
            start,
            len: span.len(),
            alternatives,
            complete: !complete.is_empty(),
            prefix: last || complete.is_empty(),
            pinned,
        })
    }

    /// 从 `start` 起各种长度能读成的完整音节与叹词读法，外加一码的首字母；遇到 `'` 停。长的在前。
    pub(crate) fn spellings_from(&self, input: &str, start: usize) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        let limit = (start + MAX_SYLLABLE_LEN).min(input.len());
        for end in (start + 1..=limit).rev() {
            let span = &input[start..end];
            if span.contains('\'') {
                continue;
            }
            let code = self.code(span);
            let mut push = |text: &str| {
                if self.fits(span, text) && !found.iter().any(|known| known == text) {
                    found.push(text.to_owned());
                }
            };
            if self.pinned_syllable(span) {
                push(span);
            }
            for text in self.syllables.get(&code).into_iter().flatten() {
                push(text);
            }
            for (text, _) in INTERJECTIONS {
                if text.len() > 1 && code == self.keypad.codes(text) {
                    push(text);
                }
            }
            if end == start + 1 {
                for text in self.prefixes.get(&code).into_iter().flatten() {
                    push(text);
                }
            }
        }
        found
    }

    /// 一段输入的码：键码原样，已选定的字母换成所在键的码。
    fn code(&self, span: &str) -> String {
        span.chars()
            .map(|c| self.keypad.code_of(c).unwrap_or(c))
            .collect()
    }
}
