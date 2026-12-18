//! 九宫格方案的开关与并键键盘，以及随键盘和模糊音规则一起换的码表。

use std::sync::Arc;

use crate::engine::Engine;
use crate::nine_key::{CodeTable, Keypad};
use crate::shuangpin::Layout;

impl Engine {
    /// 九宫格方案开关（手机 9 键或 14 键，见 [`Self::set_keypad`]）。与双拼、注音一样是输入方案，不是模式。
    pub fn set_nine_key(&mut self, on: bool) {
        if self.nine_key != on {
            self.chain.clear_code_words();
        }
        self.nine_key = on;
        self.forget_span_cache();
    }

    pub fn is_nine_key(&self) -> bool {
        self.nine_key
    }

    /// 九宫格方案用哪种并键键盘：九键的数字键，或十四键（全键盘两两并键）。只在 [`Self::set_nine_key`] 开着时起作用；
    /// 换键盘时缓冲区里的码对不上，壳先清掉组句再换。
    pub fn set_keypad(&mut self, keypad: Keypad) {
        if self.keypad != keypad {
            self.chain.clear_code_words();
            self.keypad = keypad;
            self.rebuild_nine_key_fuzzy_table();
        }
        self.forget_span_cache();
    }

    pub fn keypad(&self) -> Keypad {
        self.keypad
    }

    /// 并键键盘改用双拼编码（十四键小鹤）：缓冲区里仍是并键码，只是每两码读一个
    /// 双拼音节、码表换成双拼并键表。`None` 回全拼并键。只在 [`Self::set_nine_key`]
    /// 开着时起作用；换编码时缓冲区里的码对不上，壳先清掉组句再换。
    pub fn set_keypad_shuangpin(&mut self, layout: Option<Arc<Layout>>) {
        let changed = match (&self.keypad_shuangpin, &layout) {
            (Some(old), Some(new)) => old.key() != new.key(),
            (None, None) => false,
            _ => true,
        };
        if changed {
            self.chain.clear_code_words();
            self.keypad_shuangpin = layout;
            self.rebuild_nine_key_fuzzy_table();
        }
        self.forget_span_cache();
    }

    pub fn keypad_shuangpin(&self) -> Option<&Arc<Layout>> {
        self.keypad_shuangpin.as_ref()
    }

    pub(in crate::engine) fn nine_key_table(&self) -> &CodeTable {
        self.nine_key_fuzzy_table
            .as_ref()
            .unwrap_or_else(|| self.keypad.table())
    }

    pub(super) fn rebuild_nine_key_fuzzy_table(&mut self) {
        let extra = self.fuzzy.virtual_syllables();
        self.nine_key_fuzzy_table = match &self.keypad_shuangpin {
            Some(layout) => Some(CodeTable::build_shuangpin(self.keypad, layout, &extra)),
            None if extra.is_empty() => None,
            None => Some(CodeTable::build_with_extra(self.keypad, &extra)),
        };
    }
}
