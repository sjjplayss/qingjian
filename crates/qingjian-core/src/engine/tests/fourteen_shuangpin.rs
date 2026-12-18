//! 十四键双拼（十四键小鹤）：原十四键并键键盘，编码换成双拼两键一音节再并键消歧。

use std::sync::Arc;

use super::*;
use crate::nine_key::Keypad;
use crate::shuangpin::Scheme;

fn fourteen_shuangpin() -> Engine {
    let dict = Dictionary::parse(
        "你好\tni hao\t9000\n双拼\tshuang pin\t9000\n小鹤\txiao he\t9000\n中国\tzhong guo\t9000\n爱\tai\t8000\n啊\ta\t8000\n二\ter\t8000\n好\thao\t8000\n",
    )
    .unwrap();
    let mut engine = Engine::new(dict);
    engine.set_nine_key(true);
    engine.set_keypad(Keypad::Fourteen);
    engine.set_keypad_shuangpin(Some(Arc::new(Scheme::Xiaohe.layout().clone())));
    engine
}

#[test]
fn paired_codes_decode_xiaohe_syllables() {
    // 你好 nihc → BUGC；双拼 ulpb → ULOB；小鹤 xnhe → ZBGE；中国 vsgo → CAGO
    let mut engine = fourteen_shuangpin();
    for (codes, word, marked) in [
        ("BUGC", "你好", "ni'hao"),
        ("ULOB", "双拼", "shuang'pin"),
        ("ZBGE", "小鹤", "xiao'he"),
        ("CAGO", "中国", "zhong'guo"),
    ] {
        engine.set_input(codes);
        let query = engine.query().unwrap();
        assert_eq!(query.candidates.items[0].text, word, "{codes}");
        assert_eq!(query.marked_text(), marked, "{codes}");
    }
}

#[test]
fn zero_initial_syllables_decode() {
    // 爱 ad → AD；啊 aa → AA；二 er → EE（零声母首字母双写）
    let mut engine = fourteen_shuangpin();
    for (codes, word) in [("AD", "爱"), ("AA", "啊"), ("EE", "二")] {
        engine.set_input(codes);
        let query = engine.query().unwrap();
        assert!(
            query.candidates.items.iter().any(|c| c.text == word),
            "{codes} 应能出 {word}，实际 {:?}",
            query
                .candidates
                .items
                .iter()
                .map(|c| c.text.as_str())
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn single_code_reads_initials() {
    // 只打一码（简拼 / 打了一半）：B 键是 b / n，候选里要有 n 开头的你好或 b 开头的词
    let mut engine = fourteen_shuangpin();
    engine.set_input("B");
    let query = engine.query().unwrap();
    assert!(!query.candidates.items.is_empty());
}

#[test]
fn commit_consumes_two_codes_per_syllable() {
    // 选词「你好」消耗 BUGC 四码；单字「好」(hao，3 字母) 只消耗 GC 两码
    let mut engine = fourteen_shuangpin();
    engine.set_input("BUGC");
    let query = engine.query().unwrap();
    let nihao = query.candidates.items[0].clone();
    assert_eq!(nihao.text, "你好");
    assert_eq!(engine.commit(&nihao), "你好");
    assert_eq!(engine.composition().text(), "");

    engine.set_input("GC");
    let query = engine.query().unwrap();
    let hao = query
        .candidates
        .items
        .into_iter()
        .find(|c| c.text == "好")
        .unwrap();
    assert_eq!(engine.commit(&hao), "好");
    assert_eq!(engine.composition().text(), "");
}

#[test]
fn pin_and_unpin_round_trip_through_shuangpin_codes() {
    let mut engine = fourteen_shuangpin();
    engine.set_input("BUGC");
    assert!(engine.pin_nine_key("ni"));
    assert_eq!(engine.composition().text(), "ni'GC");
    let query = engine.query().unwrap();
    assert_eq!(query.candidates.items[0].text, "你好");
    // 退格把选定的 ni 退回双拼并键码 BU，不是全拼的码
    engine.set_input("BU");
    assert!(engine.pin_nine_key("ni"));
    engine.backspace(false);
    assert_eq!(engine.composition().text(), "BU");
}

#[test]
fn pinned_letter_filters_by_shuangpin_key() {
    // 长按选定第二键的 i（BU 里的 U 键选 i）：只剩 ni / bi 一类，候选仍出你好
    let mut engine = fourteen_shuangpin();
    engine.set_input("BiGC");
    let query = engine.query().unwrap();
    assert_eq!(query.candidates.items[0].text, "你好");
}
